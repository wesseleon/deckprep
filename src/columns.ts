// What the track list and the inspector can show. Settings (here and in the native
// Settings window, Settings.swift) lists these; keep the two lists the same.

/** The track list's optional columns, in the order they appear. */
export const COLUMN_CHOICES = [
  { key: "album", name: "Album" },
  { key: "albumArtist", name: "Album Artist" },
  { key: "remixer", name: "Remixer" },
  { key: "genre", name: "Genre" },
  { key: "label", name: "Label" },
  { key: "year", name: "Year" },
  { key: "trackNumber", name: "Track Number" },
  { key: "bpm", name: "BPM" },
  { key: "key", name: "Key" },
  { key: "energy", name: "Energy" },
  { key: "lufs", name: "Loudness (LUFS)" },
  { key: "cues", name: "Hot Cues" },
  { key: "duration", name: "Time" },
  { key: "format", name: "Format" },
  { key: "bitrate", name: "Bit Rate" },
  { key: "sampleRate", name: "Sample Rate" },
  { key: "size", name: "Size" },
  { key: "comment", name: "Comment" },
  { key: "isrc", name: "ISRC" },
  { key: "folder", name: "Folder" },
  { key: "fileName", name: "File Name" },
] as const;

export type ColumnKey = (typeof COLUMN_CHOICES)[number]["key"];

/** What a new install shows (DEFAULT_COLUMNS in settings.rs). */
export const DEFAULT_COLUMNS: ColumnKey[] = ["album", "genre", "bpm", "key", "energy", "lufs", "duration", "format"];

/** The inspector's sections that can be hidden. */
export const INSPECTOR_SECTIONS = [
  { key: "album", name: "Album" },
  { key: "sound", name: "Sound (genre, BPM, key)" },
  { key: "cues", name: "Hot Cues" },
  { key: "more", name: "More (label, comment, ISRC)" },
  { key: "matches", name: "Matches" },
  { key: "analysis", name: "Analysis" },
  { key: "loudness", name: "Loudness" },
  { key: "quality", name: "Quality" },
  { key: "file", name: "File" },
] as const;

export type InspectorSection = (typeof INSPECTOR_SECTIONS)[number]["key"];

/** Columns the header's menu used to hide, kept in the browser before they moved to Settings. */
const OLD_HIDDEN_KEY = "deckprep.hiddenColumns";

/** The old hidden columns as a Settings list, once; null when there's nothing to move. */
export function migrateHiddenColumns(): ColumnKey[] | null {
  const raw = localStorage.getItem(OLD_HIDDEN_KEY);
  if (raw === null) return null;
  localStorage.removeItem(OLD_HIDDEN_KEY);
  try {
    const hidden = new Set<string>(JSON.parse(raw));
    return DEFAULT_COLUMNS.filter((c) => !hidden.has(c));
  } catch {
    return null;
  }
}
