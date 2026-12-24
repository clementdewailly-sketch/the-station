// Lecture des QR codes dans un fil à part : l'image de la caméra reste fluide.

/// <reference lib="webworker" />
import { prepareZXingModule, readBarcodes } from "zxing-wasm/reader";
import wasm from "zxing-wasm/reader/zxing_reader.wasm?url";

prepareZXingModule({ overrides: { locateFile: () => new URL(wasm, self.location.href).href } });

self.onmessage = async ({ data }: MessageEvent<ImageData>) => {
  try {
    const [found] = await readBarcodes(data, { formats: ["QRCode"], maxNumberOfSymbols: 1, tryHarder: false, tryInvert: false, tryDownscale: false });
    postMessage({ bytes: found?.isValid ? found.bytes : null });
  } catch (e) {
    postMessage({ bytes: null, error: e instanceof Error ? e.message : String(e) });
  }
};
