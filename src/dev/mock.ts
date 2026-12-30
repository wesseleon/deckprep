// Development only: a stand-in for the Rust side so the interface can be
// opened in a plain browser (npm run dev). Never part of a release build.
import type { LibraryView, SettingsView, Tags, TrackItem } from "../api";

const tags = (t: Partial<Tags>): Tags => ({
  title: "", artist: "", albumArtist: "", album: "", trackNumber: null, discNumber: null, genre: "", year: null,
  label: "", remixer: "", comment: "", isrc: "", bpm: null, key: "", ...t,
});

const SAMPLE: [string, string, string, string, number, string][] = [
  ["Finally", "Kings of Tomorrow", "It's in the Lifestyle", "House", 120.09, "10A"],
  ["99 Remix", "Lauryn Hill", "", "Groovy", 127.02, "8A"],
  ["Music Sounds Better With You", "Stardust", "Music Sounds Better With You", "House", 124, "5B"],
  ["Lady (Hear Me Tonight)", "Modjo", "Modjo", "House", 126, "11B"],
  ["Ain't Nobody", "Chaka Khan", "I Feel for You", "Disco", 104.5, "4A"],
  ["Gypsy Woman", "Crystal Waters", "Surprise", "House", 122, "9A"],
];

function track(i: number): TrackItem {
  const [title, artist, album, genre, bpm, key] = SAMPLE[i % SAMPLE.length];
  const current = tags(i % 3 === 0 ? { title: "", artist: "" } : { title, artist, album, genre, bpm, key });
  const proposed = tags({ title, artist, album, genre, bpm, key, year: 1999 + (i % 10) });
  const status = i % 4 === 0 ? "new" : i % 7 === 0 ? "outdated" : "ready";
  return {
    id: `/Groovy/${i}.mp3`, path: `/Volumes/STICK/Groovy/${i}.mp3`, stickPath: `/Groovy/${String(i).padStart(2, "0")} ${artist} - ${title}.mp3`,
    fileName: `${String(i).padStart(2, "0")} ${artist} - ${title}.mp3`, folder: i % 2 ? "Groovy" : "House", status,
    info: { duration: 200 + i * 7, bitrate: 320, sampleRate: 44100, bitDepth: 16, size: 9_000_000 + i * 1000, format: i % 5 === 0 ? "flac" : "mp3", lossless: i % 5 === 0 },
    current, proposed: status === "ready" && i % 2 ? current : proposed, currentArt: null, proposedArt: null,
    analysis: status === "ready" ? null : { bpm, gridStart: 0.112, key, beatConfidence: 0.8, keyConfidence: 0.3, lufs: -8.4, energy: 7, duration: 200 },
    candidates: i % 3 === 0 ? [{ source: "deezer", tags: proposed, duration: 200, artworkUrl: null, score: 0.93, url: null }, { source: "itunes", tags: proposed, duration: 201, artworkUrl: null, score: 0.74, url: null }] : [],
    pdbId: status === "new" ? null : i, fixExtension: i === 5 ? "m4a" : null, convertTo: i % 5 === 0 ? "FLAC 16-bit 44.1 kHz" : null, skip: i === 9, error: i === 11 ? "Couldn't decode: unexpected end of file" : null,
    currentCues: [], cues: i === 2 ? [{ slot: 1, ms: 32_000, loopEndMs: null, comment: "", color: 0 }] : [],
  };
}

const library: LibraryView = {
  root: "/Volumes/STICK", name: "STICK", hasExport: true,
  tracks: Array.from({ length: 60 }, (_, i) => track(i)),
  playlists: [
    { id: "stick:1", name: "DISCO", source: "stick", url: null, trackIds: ["/Groovy/1.mp3"], missing: [] },
    { id: "sp:1", name: "Friday warm-up", source: "spotify", url: null, trackIds: ["/Groovy/2.mp3", "/Groovy/3.mp3"], missing: [] },
  ],
};

const settings: SettingsView = {
  version: "0.1.0", secrets: [], glassSupported: true, soundcloudSignIn: false,
  settings: {
    destination: null, layout: "keepFolders", writeTags: true, embedArtwork: true, keyNotation: "camelot", folderPlaylists: true,
    retireOneLibrary: true, engineLibrary: false, output: { format: "flac", bitDepth: 16, sampleRate: 44100, mp3: "cbr320", convertLossy: false },
    minBpm: 85, maxBpm: 175, roundBpm: true, autoApplyScore: 0.9, aiModel: "claude-opus-5-6",
    aiProvider: "apple",
    aiBaseUrl: "",
    rename: false,
    filePattern: "{artist} - {title}",
    folderPattern: "{genre}/{artist}", theme: "system", accent: "system", checkUpdates: false, glass: true, online: true,
    spotifyClientId: "", soundcloudClientId: "", recent: ["/Volumes/STICK"],
  },
};

const handlers: Record<string, (a: Record<string, unknown>) => unknown> = {
  get_settings: () => settings,
  save_settings: (a) => ((settings.settings = a.settings as SettingsView["settings"]), library),
  list_volumes: () => [{ path: "/Volumes/STICK", name: "STICK", hasExport: true }, { path: "/Volumes/BACKUP", name: "BACKUP", hasExport: false }],
  cache_size: () => 48_300_000,
  clear_cache: () => 48_300_000,
  forget_secrets: () => null,
  open_help: () => null,
  open_settings: () => null,
  analyze_tracks: () => new Promise((r) => setTimeout(r, 1200)),
  lookup_tracks: () => new Promise((r) => setTimeout(r, 1200)),
  open_library: () => library,
  get_library: () => library,
  update_track: (a) => {
    const t = library.tracks.find((x) => x.id === a.id)!;
    t.proposed = a.proposed as Tags;
    t.skip = a.skip as boolean;
    return { ...t };
  },
};

export function installMock() {
  let n = 0;
  (window as unknown as Record<string, unknown>).__TAURI_INTERNALS__ = {
    metadata: { currentWindow: { label: "main" }, currentWebview: { label: "main", windowLabel: "main" } },
    convertFileSrc: (p: string) => p,
    transformCallback: () => ++n,
    invoke: async (cmd: string, args: Record<string, unknown>) => {
      if (cmd === "plugin:menu|new") return [++n, `mock-${n}`];
      if (cmd.startsWith("plugin:")) return cmd.endsWith("listen") ? ++n : null;
      const h = handlers[cmd];
      if (!h) throw `mock: ${cmd} not available in the browser`;
      return structuredClone(h(args ?? {}));
    },
  };
  (window as unknown as Record<string, unknown>).__TAURI_EVENT_PLUGIN_INTERNALS__ = { unregisterListener: () => {} };
  const q = new URLSearchParams(location.search);
  if (q.get("platform")) (window as unknown as Record<string, unknown>).__MOCK_PLATFORM__ = q.get("platform");
  if (q.get("theme")) settings.settings.theme = q.get("theme") as "light" | "dark";
}
