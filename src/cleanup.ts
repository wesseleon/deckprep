// Clean Up Names: evens out genre spellings and featured-artist forms across the library.
// Only spellings already in the library are used (the most common one wins), so names like
// "deadmau5" keep their own case. Everything lands in the proposed tags, for review.
import type { TrackItem } from "./api";

export interface CleanUpChange {
  id: string;
  field: "genre" | "artist" | "title";
  from: string;
  to: string;
}

/** Well-known genres whose spellings vary beyond case and punctuation. */
const GENRE_NAMES: [RegExp, string][] = [
  [/^(dnb|d ?n ?b|d ?& ?b|drum ?(n|and|&|'n'|’n’) ?bass)$/i, "Drum & Bass"],
  [/^hip ?-?hop$/i, "Hip-Hop"],
  [/^(r ?& ?b|rnb|r ?n ?b)$/i, "R&B"],
  [/^(uk ?g|ukg|uk ?garage)$/i, "UK Garage"],
  [/^(2 ?step|two ?step)$/i, "2-Step"],
  [/^(edm|electronic dance music)$/i, "EDM"],
];

/** Same word for comparing: no case, spaces, dashes or underscores. */
const keyOf = (s: string) => s.normalize("NFKC").toLowerCase().replace(/[\s_\-./]+/g, "");

/** Whitespace evened out, and no stray separators at the ends. */
const tidy = (s: string) => s.replace(/\s+/g, " ").replace(/^[\s,;/-]+|[\s,;/-]+$/g, "");

/** "ft", "Ft.", "featuring", "Feat" → "feat."; also inside brackets. */
export function evenFeat(s: string): string {
  return tidy(s.replace(/([(\[\s])(?:ft|feat|featuring)\.?(?=\s)/gi, "$1feat."));
}

/** A spelling's score: mixed case beats ALL CAPS and all lower-case. */
const caseScore = (s: string) => (s !== s.toUpperCase() && s !== s.toLowerCase() ? 1 : 0);

/** For each group of spellings that mean the same, the one to keep. */
function canonical(values: string[], named?: (k: string) => string | undefined): Map<string, string> {
  const groups = new Map<string, Map<string, number>>();
  for (const v of values) {
    const t = tidy(v);
    if (!t) continue;
    const k = keyOf(t);
    const g = groups.get(k) ?? new Map<string, number>();
    g.set(t, (g.get(t) ?? 0) + 1);
    groups.set(k, g);
  }
  const out = new Map<string, string>();
  for (const [k, g] of groups) {
    const best = named?.(k) ?? [...g.entries()].sort((a, b) => caseScore(b[0]) - caseScore(a[0]) || b[1] - a[1] || a[0].localeCompare(b[0]))[0][0];
    out.set(k, best);
  }
  return out;
}

export function cleanUpNames(tracks: TrackItem[]): CleanUpChange[] {
  const changes: CleanUpChange[] = [];
  const genreNamed = (k: string) => GENRE_NAMES.find(([re]) => re.test(k))?.[1];
  const genres = canonical(tracks.map((t) => t.proposed.genre), (k) => genreNamed(k) ?? GENRE_NAMES.find(([re]) => re.test(k.replace(/&/g, " & ")))?.[1]);
  const artists = canonical(tracks.map((t) => evenFeat(t.proposed.artist)));
  for (const t of tracks) {
    const g = tidy(t.proposed.genre);
    const gTo = g ? genres.get(keyOf(g)) ?? g : "";
    if (gTo !== t.proposed.genre) changes.push({ id: t.id, field: "genre", from: t.proposed.genre, to: gTo });
    const a = evenFeat(t.proposed.artist);
    const aTo = a ? artists.get(keyOf(a)) ?? a : "";
    if (aTo !== t.proposed.artist) changes.push({ id: t.id, field: "artist", from: t.proposed.artist, to: aTo });
    const title = evenFeat(t.proposed.title);
    if (title !== t.proposed.title) changes.push({ id: t.id, field: "title", from: t.proposed.title, to: title });
  }
  return changes;
}

/** Share of the checks a library passes, 0–100, with what's missing. */
export interface Health {
  score: number;
  checks: { label: string; missing: number; filter?: "problems" | "quality" | "process" | "noGenre" | "noCover"; noun?: string }[];
}

export function libraryHealth(tracks: TrackItem[], issues: (t: TrackItem) => number): Health {
  const n = tracks.length || 1;
  const count = (f: (t: TrackItem) => boolean) => tracks.filter(f).length;
  const checks = [
    { label: "Title and artist", missing: count((t) => !t.proposed.title.trim() || !t.proposed.artist.trim()), filter: "problems" as const },
    { label: "Genre", missing: count((t) => !t.proposed.genre.trim()), filter: "noGenre" as const },
    { label: "Cover", missing: count((t) => !t.proposedArt && !t.currentArt), filter: "noCover" as const },
    { label: "BPM and key", missing: count((t) => !t.proposed.bpm || !t.proposed.key), filter: "process" as const },
    { label: "Audio quality", missing: count((t) => issues(t) > 0), filter: "quality" as const, noun: "with problems" },
  ];
  const passed = checks.reduce((sum, c) => sum + (n - c.missing), 0);
  return { score: Math.round((passed / (n * checks.length)) * 100), checks };
}
