// Envoi du PC à l'iPhone par une suite de QR codes, sans réseau ni compte.
//
// Les données compressées sont coupées en blocs. Chaque code porte un mélange
// (ou exclusif) de blocs tirés au sort d'après son numéro : peu importe lesquels
// sont lus, manqués ou lus deux fois, il en suffit d'à peine plus que de blocs.
//
// Un code : « TS », version, empreinte du tout (4 octets), taille du tout (4),
// numéro (4), puis le mélange.

const HEAD = 15;
const FORMAT = 1;
/** Au-delà, ce n'est pas un envoi de l'app (un compte très rempli fait 60 à 100 Ko). */
const MAX = 4 * 1024 * 1024;

/** Octets de données par code : le plus gros qui tient dans un QR code de cette version. */
export const SIZES = { fast: 1003 - HEAD, easy: 425 - HEAD };

let table: Uint32Array | undefined;
function crc32(bytes: Uint8Array): number {
  table ??= Uint32Array.from({ length: 256 }, (_, n) => {
    for (let k = 0; k < 8; k++) n = n & 1 ? (n >>> 1) ^ 0xedb88320 : n >>> 1;
    return n;
  });
  let c = ~0;
  for (const b of bytes) c = (c >>> 8) ^ table[(c ^ b) & 255];
  return ~c >>> 0;
}

/** Blocs mélangés dans le code n° `seq` : un bit par bloc, une chance sur deux. */
function mix(seq: number, count: number): Uint32Array {
  const bits = new Uint32Array(Math.ceil(count / 32));
  let a = Math.imul(seq + 1, 0x9e3779b1);
  for (let i = 0; i < bits.length; i++) {
    a = (a + 0x6d2b79f5) | 0;
    let t = Math.imul(a ^ (a >>> 15), 1 | a);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    bits[i] = t ^ (t >>> 14);
  }
  if (count % 32) bits[bits.length - 1] &= 2 ** (count % 32) - 1;
  if (bits.every((b) => !b)) bits[0] = 1;
  return bits;
}

function xor(into: Uint8Array | Uint32Array, from: Uint8Array | Uint32Array) {
  for (let i = 0; i < from.length; i++) into[i] ^= from[i];
}

async function through(bytes: Uint8Array<ArrayBuffer>, stream: CompressionStream | DecompressionStream): Promise<Uint8Array<ArrayBuffer>> {
  return new Uint8Array(await new Response(new Blob([bytes]).stream().pipeThrough(stream)).arrayBuffer());
}
export const squeeze = (text: string) => through(new TextEncoder().encode(text), new CompressionStream("deflate-raw"));
export const expand = async (bytes: Uint8Array<ArrayBuffer>) => new TextDecoder().decode(await through(bytes, new DecompressionStream("deflate-raw")));

/** Fabrique les codes d'un envoi, sans fin. */
export class Sender {
  readonly blocks: number;
  private id: number;
  private data: Uint8Array;
  private size: number;
  constructor(data: Uint8Array, size: number) {
    this.data = data;
    this.size = size;
    this.blocks = Math.ceil(data.length / size);
    this.id = crc32(data);
  }
  frame(seq: number): Uint8Array {
    const out = new Uint8Array(HEAD + this.size);
    const v = new DataView(out.buffer);
    out.set([0x54, 0x53, FORMAT]);
    v.setUint32(3, this.id);
    v.setUint32(7, this.data.length);
    v.setUint32(11, seq);
    const bits = mix(seq, this.blocks);
    const body = out.subarray(HEAD);
    for (let i = 0; i < this.blocks; i++) if (bits[i >> 5] & (1 << (i & 31))) xor(body, this.data.subarray(i * this.size, (i + 1) * this.size));
    return out;
  }
}

interface Row { bits: Uint32Array; body: Uint8Array }

/** Reconstitue un envoi à partir des codes lus, dans n'importe quel ordre. */
export class Receiver {
  private key = "";
  private rows: (Row | undefined)[] = [];
  private seen = new Set<number>();
  private size = 0;
  private length = 0;
  private id = 0;
  have = 0;
  blocks = 0;
  get part() {
    return this.blocks ? this.have / this.blocks : 0;
  }

  /** Ajoute un code. `false` : il ne vient pas de The Station. */
  add(frame: Uint8Array): boolean {
    if (frame.length <= HEAD || frame[0] !== 0x54 || frame[1] !== 0x53 || frame[2] !== FORMAT) return false;
    const v = new DataView(frame.buffer, frame.byteOffset, frame.length);
    const [id, length, seq] = [v.getUint32(3), v.getUint32(7), v.getUint32(11)];
    if (!length || length > MAX) return false;
    const size = frame.length - HEAD;
    const key = `${id} ${length} ${size}`;
    // Autre envoi, ou codes d'une autre taille : on repart de zéro.
    if (key !== this.key) Object.assign(this, { key, id, length, size, have: 0, blocks: Math.ceil(length / size), rows: [], seen: new Set() });
    if (this.seen.has(seq) || this.have === this.blocks) return true;
    this.seen.add(seq);
    const row: Row = { bits: mix(seq, this.blocks), body: frame.slice(HEAD) };
    for (let i = 0; i < this.blocks; i++) {
      if (!(row.bits[i >> 5] & (1 << (i & 31)))) continue;
      const known = this.rows[i];
      if (!known) {
        this.rows[i] = row;
        this.have++;
        break;
      }
      xor(row.bits, known.bits);
      xor(row.body, known.body);
    }
    return true;
  }

  /** Les données, une fois assez de codes lus. */
  done(): Uint8Array<ArrayBuffer> | null {
    if (!this.blocks || this.have < this.blocks) return null;
    const rows = (this.rows as Row[]).map((r) => ({ bits: r.bits, body: r.body.slice() }));
    for (let i = this.blocks - 1; i >= 0; i--)
      for (let j = i + 1; j < this.blocks; j++) if (rows[i].bits[j >> 5] & (1 << (j & 31))) xor(rows[i].body, rows[j].body);
    const all = new Uint8Array(this.blocks * this.size);
    rows.forEach((r, i) => all.set(r.body, i * this.size));
    const data = all.slice(0, this.length);
    if (crc32(data) === this.id) return data;
    this.key = "";
    this.have = this.blocks = 0;
    return null;
  }
}
