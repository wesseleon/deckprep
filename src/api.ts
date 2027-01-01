// Typed wrappers around the Rust commands, and the shapes they return.
import { invoke, convertFileSrc } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

export interface Tags {
  title: string;
  artist: string;
  albumArtist: string;
  album: string;
  trackNumber: number | null;
  discNumber: number | null;
  genre: string;
  year: number | null;
  label: string;
  remixer: string;
  comment: string;
  isrc: string;
  bpm: number | null;
  /** Camelot, e.g. "8A". */
  key: string;
}

export interface Artwork {
  path: string;
  thumb: string;
  width: number;
  height: number;
  source: string;
}

export interface Analysis {
  bpm: number;
  gridStart: number;
  key: string;
  beatConfidence: number;
  keyConfidence: number;
  lufs: number | null;
  energy: number;
  duration: number;
  /** Highest sample level, dBFS; null for analyses from before the quality checks. */
  peakDb?: number | null;
  /** Where the highs stop sharply, when they do. */
  cutoffHz?: number | null;
  issues?: QualityIssue[];
}

export interface QualityIssue {
  kind: "fakeLossless" | "lowSource" | "clipping" | "mono" | "silentChannel" | "leadingSilence" | "trailingSilence" | "lowBitrate" | "highRate" | "heAac";
  text: string;
}

export interface Candidate {
  source: string;
  tags: Tags;
  duration: number | null;
  artworkUrl: string | null;
  score: number;
  url: string | null;
}

export type Status = "ready" | "new" | "outdated";

export interface AudioInfo {
  duration: number;
  bitrate: number;
  sampleRate: number;
  bitDepth: number;
  size: number;
  /** What the file really holds: "flac", "wav", "aiff", "alac", "aac", "mp3". */
  format: string;
  lossless: boolean;
}

export interface TrackItem {
  id: string;
  path: string;
  stickPath: string;
  fileName: string;
  folder: string;
  status: Status;
  info: AudioInfo;
  current: Tags;
  proposed: Tags;
  currentArt: Artwork | null;
  proposedArt: Artwork | null;
  analysis: Analysis | null;
  candidates: Candidate[];
  pdbId: number | null;
  /** The stick's analysis file for this track, when it has one. */
  analyzePath?: string;
  fixExtension: string | null;
  /** E.g. "FLAC 16-bit 44.1 kHz" when the output format will convert it. */
  convertTo: string | null;
  skip: boolean;
  error: string | null;
  /** Cues as the stick has them now, and as they will be written. Slot 1–8 is hot cue A–H, 0 a memory cue. */
  currentCues: CuePoint[];
  cues: CuePoint[];
  /** A favourite: written as five stars and a "Favourites" playlist. */
  favorite: boolean;
  currentFavorite: boolean;
  /** A sample (sound, loop, tool), kept apart from tracks; a "Samples" playlist on the stick. */
  sample?: boolean;
  currentSample?: boolean;
}

export interface CuePoint {
  slot: number;
  ms: number;
  loopEndMs: number | null;
  comment: string;
  color: number;
}

export const HOT_CUE_LETTERS = "ABCDEFGH";

/** Hot cue A–H in its own colour, from the tokens; yellow (C) gets dark letters. */
export const hotCueStyle = (slot: number) =>
  ({ "--hot-cue": `var(--hot-cue-${slot})`, ...(slot === 3 ? { "--hot-cue-ink": "var(--hot-cue-ink-dark)" } : {}) }) as import("react").CSSProperties;

export const cuesChanged = (t: TrackItem) => JSON.stringify(t.cues ?? []) !== JSON.stringify(t.currentCues ?? []);

/** A cue time as the players show it: m:ss.t */
export const formatCue = (ms: number) => {
  const t = Math.round(ms / 100); // tenths, rounded once so 59.96 s shows as 1:00.0
  return `${Math.floor(t / 600)}:${((t % 600) / 10).toFixed(1).padStart(4, "0")}`;
};

export type DjApp = "rekordbox" | "traktor" | "serato";

export interface FoundLibrary {
  app: DjApp;
  path: string;
}

export interface ImportSummary {
  app: DjApp;
  /** Tracks in the other app's library, and how many of them are open here. */
  found: number;
  matched: number;
  details: number;
  cues: number;
  favorites: number;
  playlists: number;
  ids: string[];
}

export const DJ_APP_NAME: Record<DjApp, string> = { rekordbox: "rekordbox", traktor: "Traktor", serato: "Serato DJ" };

export interface RemoteTrack {
  source: string;
  tags: Tags;
  duration: number | null;
  artworkUrl: string | null;
  url: string | null;
}

export interface Playlist {
  id: string;
  name: string;
  source: "folder" | "spotify" | "soundcloud" | "deezer" | "stick" | "pasted" | "gig" | "smart" | "rekordbox" | "traktor" | "serato";
  url: string | null;
  trackIds: string[];
  missing: RemoteTrack[];
}

export type MixStyle = "blend" | "rolling" | "dropSwap";

export interface MixStep {
  /** Seconds into track A. */
  at: number;
  action: string;
  detail: string;
}

/** How to get from track A into track B. Times are seconds of the track they name. */
export interface Transition {
  style: MixStyle;
  bars: number;
  aStart: number;
  bStart: number;
  aBassSwap: number;
  aEnd: number;
  bEnd: number;
  pitch: number;
  tempoRatio: number;
  doubleDrop: boolean;
  keyMatch: number;
  keyNote: string;
  steps: MixStep[];
}

export interface Handover {
  from: string;
  to: string;
  suggested: MixStyle;
  transition: Transition;
}

export type ChapterKind = "warmUp" | "opening" | "build" | "peak" | "afterPeak" | "closing" | "sunrise" | "backToBack";

export interface Chapter {
  kind: ChapterKind;
  minutes: number;
  trackIds: string[];
}

export interface DjSet {
  id: string;
  name: string;
  chapters: Chapter[];
  /** The style chosen per handover, by "fromId>toId". */
  styles: [string, MixStyle][];
}

export interface Gig {
  id: string;
  name: string;
  venue: string;
  /** "2026-12-31" */
  date: string;
  /** "23:00" */
  start: string;
  slotMinutes: number;
  setIds: string[];
}

/** A saved filter. Empty or zero fields don't filter. */
export interface SmartCrate {
  id: string;
  name: string;
  genres: string[];
  bpmMin: number;
  bpmMax: number;
  energyMin: number;
  energyMax: number;
  keys: string[];
  keyNeighbours: boolean;
  yearMin: number;
  yearMax: number;
  addedDays: number;
  favourites: boolean;
}

export interface Planner {
  sets: DjSet[];
  gigs: Gig[];
  crates: SmartCrate[];
}

export interface LibraryView {
  root: string | null;
  name: string;
  hasExport: boolean;
  tracks: TrackItem[];
  playlists: Playlist[];
  /** Unapplied work saved in an earlier run, to pick up or let go. */
  restorable?: { savedAt: number; tracks: number; playlists: number } | null;
}

export interface CueBatch {
  tracks: TrackItem[];
  /** [track id, reason] for tracks left as they were. */
  skipped: [string, string][];
}

export type OutputFormat = "keep" | "flac" | "wav" | "aiff" | "mp3";
export type Mp3Quality = "cbr320" | "cbr256" | "cbr192" | "v0" | "v2";

export interface OutputOptions {
  format: OutputFormat;
  /** 16 or 24; null keeps the source's. */
  bitDepth: number | null;
  /** null keeps the source's. */
  sampleRate: number | null;
  mp3: Mp3Quality;
  /** Also convert MP3/AAC files (they don't get better, only bigger). */
  convertLossy: boolean;
}

export interface Settings {
  destination: string | null;
  layout: "keepFolders" | "artistAlbum" | "custom";
  writeTags: boolean;
  embedArtwork: boolean;
  keyNotation: "camelot" | "musical";
  folderPlaylists: boolean;
  retireOneLibrary: boolean;
  /** Also write an Engine DJ library (Denon, Numark). */
  engineLibrary: boolean;
  output: OutputOptions;
  minBpm: number;
  maxBpm: number;
  roundBpm: boolean;
  autoApplyScore: number;
  aiModel: string;
  aiProvider: string;
  aiBaseUrl: string;
  rename: boolean;
  filePattern: string;
  folderPattern: string;
  theme: "system" | "light" | "dark";
  /** "system", or one of ACCENTS. */
  accent: string;
  checkUpdates: boolean;
  glass: boolean;
  online: boolean;
  spotifyClientId: string;
  soundcloudClientId: string;
  /** The user's public SoundCloud profile, such as "https://soundcloud.com/name". */
  soundcloudProfile: string;
  recent: string[];
  /** Sets, gigs, smart crates and mix points. */
  planner: boolean;
  /** The track list's optional columns that are shown, in order. */
  columns: string[];
  /** Inspector sections that are hidden. */
  inspectorHidden: string[];
  links: StickLink[];
}

export type SecretName = "chatgptLogin" | "spotifyRefreshToken" | "soundcloudRefreshToken" | "spotifyClientSecret" | "soundcloudClientSecret" | "anthropicApiKey" | "openaiApiKey" | "geminiApiKey" | "mistralApiKey" | "customApiKey" | "omlxApiKey" | "openrouterApiKey";

export interface SettingsView {
  settings: Settings;
  secrets: SecretName[];
  version: string;
  /** macOS 26+ has Liquid Glass. */
  glassSupported: boolean;
  /** Windows: Mica is behind the window. */
  mica?: boolean;
  /** This build can sign in to SoundCloud. */
  soundcloudSignIn: boolean;
}

export interface Volume {
  path: string;
  name: string;
  hasExport: boolean;
  /** Its id, if it was ever linked to another stick. */
  stickId?: string | null;
}

/** Two sticks that sync with each other. */
export interface StickLink {
  a: string;
  b: string;
  aName: string;
  bName: string;
  synced?: number | null;
}

export interface SyncPlan {
  /** Files to copy to a and to b, and their size. */
  copy: [number, number];
  bytes: [number, number];
  /** Files moved aside on a and on b (removed on the other). */
  remove: [number, number];
  conflicts: string[];
}

export interface SyncReport {
  copied: [number, number];
  removed: [number, number];
  playlists: [number, number];
  planned: number;
  conflicts: string[];
  errors: [string, string][];
}

export interface Report {
  tracks: number;
  analysed: number;
  tagsWritten: number;
  copied: number;
  converted: number;
  playlists: number;
  engineTracks: number | null;
  errors: [string, string][];
  /** Exported, with a step left out and why (e.g. tags that couldn't be written). */
  notes: [string, string][];
  backup: string | null;
  destination: string;
}

export interface Progress {
  task: string;
  done: number;
  total: number;
  current: string;
}

export const api = {
  getSettings: () => invoke<SettingsView>("get_settings"),
  saveSettings: (settings: Settings) => invoke<LibraryView>("save_settings", { settings }),
  setSecret: (name: SecretName, value: string) => invoke<void>("set_secret", { name, value }),
  openSettings: (pane?: string) => invoke<void>("open_settings", { pane }),
  /** True when macOS showed its native tour sheet; false means the web view draws the tour. */
  showTour: () => invoke<boolean>("show_tour"),
  openHelp: (topic?: string) => invoke<void>("open_help", { topic }),
  forgetSecrets: () => invoke<void>("forget_secrets"),
  clearCache: () => invoke<number>("clear_cache"),
  cacheSize: () => invoke<number>("cache_size"),
  listVolumes: () => invoke<Volume[]>("list_volumes"),
  linkSticks: (a: string, b: string) => invoke<void>("link_sticks", { a, b }),
  unlinkSticks: (id: string) => invoke<void>("unlink_sticks", { id }),
  syncPlan: (a: string, b: string) => invoke<SyncPlan>("sync_plan", { a, b }),
  syncSticks: (a: string, b: string) => invoke<SyncReport>("sync_sticks", { a, b }),
  openLibrary: (path: string) => invoke<LibraryView>("open_library", { path }),
  getLibrary: () => invoke<LibraryView>("get_library"),
  updateTrack: (id: string, proposed: Tags, skip: boolean) => invoke<TrackItem>("update_track", { id, proposed, skip }),
  setCues: (id: string, cues: CuePoint[]) => invoke<TrackItem>("set_cues", { id, cues }),
  suggestCues: (id: string) => invoke<TrackItem>("suggest_cues", { id }),
  suggestCuesMany: (ids: string[], replace: boolean) => invoke<CueBatch>("suggest_cues_many", { ids, replace }),
  trashTracks: (ids: string[]) => invoke<LibraryView>("trash_tracks", { ids }),
  restoreSession: () => invoke<LibraryView>("restore_session"),
  discardSession: () => invoke<LibraryView>("discard_session"),
  updateTracks: (ids: string[], field: keyof Tags | "skip" | "favorite" | "sample", value: unknown) => invoke<TrackItem[]>("update_tracks", { ids, field, value }),
  revertTrack: (id: string) => invoke<TrackItem>("revert_track", { id }),
  analyze: (ids: string[]) => invoke<void>("analyze_tracks", { ids }),
  lookup: (ids: string[]) => invoke<void>("lookup_tracks", { ids }),
  applyCandidate: (id: string, index: number, withArtwork: boolean) => invoke<TrackItem>("apply_candidate", { id, index, withArtwork }),
  setArtwork: (id: string, source: string) => invoke<TrackItem>("set_artwork", { id, source }),
  setArtworkData: (id: string, bytes: Uint8Array) => invoke<TrackItem>("set_artwork_data", { id, bytes: Array.from(bytes) }),
  testAi: () => invoke<string>("test_ai"),
  /** Spotify sign-in in the browser; the token goes to the keychain. */
  connectSpotify: () => invoke<void>("connect_spotify"),
  connectSoundCloud: () => invoke<void>("connect_soundcloud"),
  /** One-click AI: "openrouter" signs in in the browser, "local" finds Ollama or LM Studio. */
  connectAi: (provider: "openrouter" | "local" | "chatgpt") => invoke<string>("connect_ai", { provider }),
  nativeToolbar: (state: unknown) => invoke<void>("native_toolbar", { state }),
  nativeInspector: (view: unknown) => invoke<void>("native_inspector", { view }),
  nativeImport: (state: unknown) => invoke<void>("native_import", { state }),
  /** macOS: the Apply sheet's view, or { open: false }. */
  nativeApply: (state: unknown) => invoke<void>("native_apply", { state }),
  clearArtwork: (id: string) => invoke<TrackItem>("clear_artwork", { id }),
  importPlaylist: (url: string) => invoke<Playlist>("import_playlist", { url }),
  /** A SoundCloud track link for one file: its cover and details, applied. */
  lookupSoundcloudTrack: (id: string, url: string) => invoke<TrackItem>("lookup_soundcloud_track", { id, url }),
  /** Reads the profile in Settings → SoundCloud: sets become playlists, matching files take covers and details. */
  soundcloudProfileLookup: () => invoke<SoundcloudSummary>("soundcloud_profile_lookup"),
  /** 400 columns of low, mid, high as base64; "" when the track has no 3-band waveform yet. */
  getWaveform: (id: string) => invoke<string>("get_waveform", { id }),
  /** rekordbox, Traktor and Serato libraries in their usual places. */
  findLibraries: () => invoke<FoundLibrary[]>("find_libraries"),
  /** Brings a rekordbox XML, Traktor NML or _Serato_ folder into the open tracks, for review. */
  importLibrary: (path: string) => invoke<ImportSummary>("import_library", { path }),
  removePlaylist: (id: string) => invoke<void>("remove_playlist", { id }),
  mixPoints: (ids: string[], styles: [string, MixStyle][], doubleDrop: boolean) => invoke<Handover[]>("mix_points", { ids, styles, doubleDrop }),
  getPlanner: () => invoke<Planner>("get_planner"),
  savePlanner: (planner: Planner) => invoke<void>("save_planner", { planner }),
  planChapters: (chapters: Chapter[], from?: string[]) => invoke<Chapter[]>("plan_chapters", { chapters, from: from ?? null }),
  crateTracks: (filter: SmartCrate) => invoke<string[]>("crate_tracks", { filter }),
  makePlaylist: (id: string, name: string, ids: string[]) => invoke<Playlist>("make_playlist", { id, name, ids }),
  exportCrate: (name: string, ids: string[], format: "rekordbox" | "traktor" | "serato", path: string) => invoke<string>("export_crate", { name, ids, format, path }),
  aiNames: (ids: string[]) => invoke<TrackItem[]>("ai_names", { ids }),
  applyChanges: () => invoke<Report>("apply_changes"),
};

export const onProgress = (f: (p: Progress) => void): Promise<UnlistenFn> => listen<Progress>("progress", (e) => f(e.payload));
export const onTracksUpdated = (f: (t: TrackItem[]) => void): Promise<UnlistenFn> => listen<TrackItem[]>("tracks-updated", (e) => f(e.payload));

export const onSettingsChanged = (f: (s: SettingsView) => void): Promise<UnlistenFn> => listen<SettingsView>("settings-changed", (e) => f(e.payload));
/** The library was read again: settings changed, or files were added, moved or deleted on its drive. */
export const onLibraryChanged = (f: (l: LibraryView) => void): Promise<UnlistenFn> => listen<LibraryView>("library-changed", (e) => f(e.payload));
export const onHelpTopic = (f: (topic: string) => void): Promise<UnlistenFn> => listen<string>("help-topic", (e) => f(e.payload));
export const onSettingsPane = (f: (pane: string) => void): Promise<UnlistenFn> => listen<string>("settings-pane", (e) => f(e.payload));

/** A cached picture as a URL the web view can show. */
export const imageUrl = (path: string | undefined | null) => (path ? convertFileSrc(path) : undefined);

// ---- Helpers shared by the UI ----

export const TAG_FIELDS: (keyof Tags)[] = ["title", "artist", "albumArtist", "album", "trackNumber", "discNumber", "genre", "year", "label", "remixer", "comment", "isrc", "bpm", "key"];

export function changedFields(t: TrackItem): (keyof Tags)[] {
  return TAG_FIELDS.filter((f) => (t.current[f] ?? null) !== (t.proposed[f] ?? null));
}

export type Need = "ready" | "pending" | "process";

/** What applying would do to this track: nothing, write changes, or process it for the players. */
export function needOf(t: TrackItem): Need {
  if (t.skip) return "ready";
  if (t.status !== "ready" || t.fixExtension || t.convertTo) return "process";
  if (changedFields(t).length > 0 || t.proposedArt || cuesChanged(t) || t.favorite !== t.currentFavorite) return "pending";
  return "ready";
}

export const CAMELOT = Array.from({ length: 12 }, (_, i) => i + 1).flatMap((n) => [`${n}A`, `${n}B`]);

const MUSICAL: Record<string, string> = {
  "1A": "Abm", "1B": "B", "2A": "Ebm", "2B": "F#", "3A": "Bbm", "3B": "Db", "4A": "Fm", "4B": "Ab",
  "5A": "Cm", "5B": "Eb", "6A": "Gm", "6B": "Bb", "7A": "Dm", "7B": "F", "8A": "Am", "8B": "C",
  "9A": "Em", "9B": "G", "10A": "Bm", "10B": "D", "11A": "F#m", "11B": "A", "12A": "Dbm", "12B": "E",
};

export const keyLabel = (camelot: string, notation: Settings["keyNotation"]) => (notation === "musical" ? MUSICAL[camelot] ?? camelot : camelot);

export function formatDuration(s: number) {
  if (!s) return "";
  // Round the whole first, so 4:59.6 becomes 5:00 and not 4:60.
  const t = Math.round(s);
  return `${Math.floor(t / 60)}:${String(t % 60).padStart(2, "0")}`;
}

/** The macOS accent colours, in System Settings' order, then Deckprep's lime (colours as in tokens.css). */
export const ACCENTS = [
  { id: "blue", name: "Blue", color: "#0a84ff" },
  { id: "purple", name: "Purple", color: "#a550a7" },
  { id: "pink", name: "Pink", color: "#f74f9e" },
  { id: "red", name: "Red", color: "#ff5257" },
  { id: "orange", name: "Orange", color: "#f7821b" },
  { id: "yellow", name: "Yellow", color: "#ffc600" },
  { id: "green", name: "Green", color: "#62ba46" },
  { id: "graphite", name: "Graphite", color: "#8c8c8c" },
  { id: "deckprep", name: "Deckprep", color: "var(--brand-strong)" },
] as const;

export interface SoundcloudSummary {
  name: string;
  sets: number;
  /** Sets the AI found that the pages didn't list. */
  aiSets: number;
  songs: number;
  matched: number;
  playlists: Playlist[];
  /** Why the AI couldn't help, if it couldn't. */
  note: string;
}
