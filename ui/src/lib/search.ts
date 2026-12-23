// Recherche tolérante : sans accents, sans majuscules, mots dans le désordre.

const marks = /[\u0300-\u036f]/g;

export const fold = (s: string): string =>
  s.normalize("NFD").replace(marks, "").toLowerCase().replace(/œ/g, "oe").replace(/[’‘]/g, "'").replace(/[\s\u00a0\u202f]+/g, " ").trim();

/** Vrai si chaque mot cherché se trouve dans le texte (déjà passé par fold). */
export const matches = (folded: string, query: string): boolean => fold(query).split(" ").every((w) => folded.includes(w));
