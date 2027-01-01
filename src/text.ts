/** One collator for every natural sort ("Track 2" before "Track 10", case and accents ignored).
 *  `localeCompare` with options builds a new one on each call, about 15 times slower. */
const collator = new Intl.Collator(undefined, { numeric: true, sensitivity: "base" });

export const naturalCompare = (a: string, b: string) => collator.compare(a, b);
