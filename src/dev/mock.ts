// Development only: a stand-in for the Rust side so the interface can be
// opened in a plain browser (npm run dev). Never part of a release build.
import type { Chapter, Handover, LibraryView, Planner, SettingsView, SmartCrate, Tags, TrackItem } from "../api";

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
    analysis: { bpm, gridStart: 0.112, key, beatConfidence: 0.8, keyConfidence: 0.3, lufs: -8.4, energy: 2 + ((i * 3) % 8), duration: 200 + i * 7, peakDb: i % 4 === 0 ? 0 : -0.8, issues: [
      ...(i % 7 === 0 ? [{ kind: "clipping" as const, text: "Clips in 212 places: the master will distort." }] : []),
      ...(i % 11 === 0 ? [{ kind: "fakeLossless" as const, text: "Cut off at 16 kHz: this was an MP3 before." }] : []),
      ...(i % 9 === 0 ? [{ kind: "leadingSilence" as const, text: "4.2 s of silence before the first beat." }] : []),
    ] },
    favorite: i % 5 === 1, currentFavorite: i % 5 === 1,
    candidates: i % 3 === 0 ? [{ source: "deezer", tags: proposed, duration: 200, artworkUrl: null, score: 0.93, url: null }, { source: "itunes", tags: proposed, duration: 201, artworkUrl: null, score: 0.74, url: null }] : [],
    pdbId: status === "new" ? null : i, fixExtension: i === 5 ? "m4a" : null, convertTo: i % 5 === 0 ? "FLAC 16-bit 44.1 kHz" : null, skip: i === 9, error: i === 11 ? "Couldn't decode: unexpected end of file" : null,
    currentCues: [], cues: i === 2 ? [{ slot: 1, ms: 32_000, loopEndMs: null, comment: "", color: 0 }] : [],
  };
}

const library: LibraryView = {
  root: "/Volumes/STICK", name: "STICK", hasExport: true,
  // ?tracks=3000 in the address tries the interface on a big library.
  tracks: Array.from({ length: Number(new URLSearchParams(location.search).get("tracks")) || 60 }, (_, i) => track(i)),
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
    spotifyClientId: "", soundcloudClientId: "", soundcloudProfile: "", recent: ["/Volumes/STICK"],
    planner: true, columns: ["album", "genre", "bpm", "key", "energy", "lufs", "duration", "format"], inspectorHidden: [], links: new URLSearchParams(location.search).has("linked") ? [{ a: "s1", b: "s2", aName: "STICK", bName: "BACKUP", synced: null }] : [],
  },
};

const handlers: Record<string, (a: Record<string, unknown>) => unknown> = {
  get_settings: () => settings,
  save_settings: (a) => ((settings.settings = a.settings as SettingsView["settings"]), library),
  list_volumes: () => [{ path: "/Volumes/STICK", name: "STICK", hasExport: true, stickId: "s1" }, { path: "/Volumes/BACKUP", name: "BACKUP", hasExport: false, stickId: "s2" }],
  sync_plan: () => ({ copy: [3, 12], bytes: [31_000_000, 142_000_000], remove: [0, 1], conflicts: [] }),
  sync_sticks: () => new Promise((r) => setTimeout(() => r({ copied: [3, 12], removed: [0, 1], playlists: [1, 2], planned: 4, conflicts: [], errors: [] }), 800)),
  cache_size: () => 48_300_000,
  clear_cache: () => 48_300_000,
  forget_secrets: () => null,
  open_help: () => null,
  open_settings: () => null,
  analyze_tracks: () => new Promise((r) => setTimeout(r, 1200)),
  lookup_tracks: () => new Promise((r) => setTimeout(r, 1200)),
  open_library: () => library,
  get_library: () => library,
  // A made-up 3-band waveform: an intro, a breakdown at 60 % and a drop.
  get_waveform: () => {
    const b: number[] = [];
    for (let i = 0; i < 400; i++) {
      const f = i / 400;
      const beat = (i % 8) < 2 ? 1 : 0.7;
      const level = f < 0.1 ? 0.45 : f > 0.58 && f < 0.66 ? 0.3 : f > 0.92 ? 0.4 : 0.95;
      const bass = f > 0.58 && f < 0.66 ? 0.05 : level * beat;
      b.push(Math.round(255 * bass), Math.round(200 * level * (0.8 + 0.2 * Math.sin(i))), Math.round(150 * level * ((i % 4) === 0 ? 1 : 0.6)));
    }
    return btoa(String.fromCharCode(...b));
  },
  find_libraries: () => [
    { app: "serato", path: "/Volumes/STICK/_Serato_" },
    { app: "traktor", path: "/Users/dj/Documents/Native Instruments/Traktor 3.11.1/collection.nml" },
  ],
  import_library: (a) =>
    new Promise((r) =>
      setTimeout(() => r({ app: String(a.path).endsWith(".nml") ? "traktor" : String(a.path).endsWith(".xml") ? "rekordbox" : "serato", found: 1240, matched: library.tracks.length, details: 12, cues: 31, favorites: 6, playlists: 4, ids: [] }), 900),
    ),
  update_tracks: (a) => {
    const list = library.tracks.filter((t) => (a.ids as string[]).includes(t.id));
    for (const t of list) {
      if (a.field === "skip" || a.field === "favorite" || a.field === "sample") (t as unknown as Record<string, unknown>)[a.field as string] = a.value;
      else (t.proposed as unknown as Record<string, unknown>)[a.field as string] = a.value;
    }
    return list.map((t) => ({ ...t }));
  },
  suggest_cues_many: (a) => {
    const list = library.tracks.filter((t) => (a.ids as string[]).includes(t.id));
    for (const t of list) t.cues = [1, 2, 3].map((slot) => ({ slot, ms: slot * 30_000, loopEndMs: null, comment: "", color: 0 }));
    return { tracks: list.map((t) => ({ ...t })), skipped: [] };
  },
  trash_tracks: (a) => ((library.tracks = library.tracks.filter((t) => !(a.ids as string[]).includes(t.id))), library),
  apply_changes: () =>
    new Promise((r) =>
      setTimeout(() => r({ tracks: library.tracks.length, analysed: 29, tagsWritten: 12, copied: 0, converted: 4, playlists: 3, engineTracks: null, errors: [["/Groovy/11.mp3", "Couldn't decode: unexpected end of file"]], notes: [], backup: "PIONEER/DECKPREP/backup-1", destination: "/Volumes/STICK" }), 1500),
    ),
  restore_session: () => library,
  discard_session: () => library,
  update_track: (a) => {
    const t = library.tracks.find((x) => x.id === a.id)!;
    t.proposed = a.proposed as Tags;
    t.skip = a.skip as boolean;
    return { ...t };
  },
};

const ids = library.tracks.map((t) => t.id);
const planner: Planner = {
  sets: [
    {
      id: "s1",
      name: "Friday Night",
      chapters: [
        { kind: "warmUp", minutes: 30, trackIds: ids.slice(1, 8) },
        { kind: "build", minutes: 30, trackIds: ids.slice(8, 15) },
        { kind: "peak", minutes: 45, trackIds: ids.slice(15, 25) },
      ],
      styles: [],
    },
    { id: "s2", name: "Sunrise", chapters: [{ kind: "sunrise", minutes: 60, trackIds: [] }], styles: [] },
  ],
  gigs: [{ id: "g1", name: "De Marktkantine", venue: "Amsterdam", date: "2027-01-08", start: "23:00", slotMinutes: 120, setIds: ["s1"] }],
  crates: [{ id: "c1", name: "Warm House", genres: ["House"], bpmMin: 118, bpmMax: 124, energyMin: 0, energyMax: 0, keys: [], keyNeighbours: false, yearMin: 0, yearMax: 0, addedDays: 0, favourites: false }],
};
const byId = new Map(library.tracks.map((t) => [t.id, t]));
const bpmOf = (t: TrackItem) => t.proposed.bpm ?? t.analysis?.bpm ?? 120;
Object.assign(handlers, {
  get_planner: () => planner,
  save_planner: (a: Record<string, unknown>) => void Object.assign(planner, a.planner),
  plan_chapters: (a: Record<string, unknown>) => {
    let k = 30;
    return (a.chapters as Chapter[]).map((c) => ({ ...c, trackIds: c.trackIds.length ? c.trackIds : ids.slice(k, (k += Math.round(c.minutes / 4))) }));
  },
  crate_tracks: (a: Record<string, unknown>) => {
    const c = a.filter as SmartCrate;
    return library.tracks.filter((t) => (!c.genres.length || c.genres.includes(t.proposed.genre)) && (!c.bpmMin || bpmOf(t) >= c.bpmMin) && (!c.bpmMax || bpmOf(t) <= c.bpmMax)).map((t) => t.id);
  },
  make_playlist: (a: Record<string, unknown>) => {
    const pl = { id: `gig:${a.id}`, name: String(a.name), source: "gig" as const, url: null, trackIds: a.ids as string[], missing: [] };
    library.playlists = [...library.playlists.filter((p) => p.id !== pl.id), pl];
    return pl;
  },
  export_crate: (a: Record<string, unknown>) => String(a.path),
  mix_points: (a: Record<string, unknown>): Handover[] => {
    const list = a.ids as string[];
    const styles = new Map(a.styles as [string, Handover["suggested"]][]);
    return list.slice(1).map((to, i) => {
      const from = list[i];
      const A = byId.get(from)!, B = byId.get(to)!;
      const bar = 240 / bpmOf(A);
      const style = styles.get(`${from}>${to}`) ?? (i % 3 === 0 ? "blend" : i % 3 === 1 ? "rolling" : "dropSwap");
      const bars = style === "blend" ? 32 : style === "rolling" ? 16 : 8;
      const aStart = A.info.duration - 40 * bar;
      const pitch = (bpmOf(A) / bpmOf(B) - 1) * 100;
      const swap = aStart + (bars / 2) * bar;
      const aEnd = aStart + bars * bar;
      const keyMatch = A.proposed.key === B.proposed.key ? 3 : i % 4 === 3 ? 0 : 2;
      return {
        from, to, suggested: "rolling",
        transition: {
          style, bars, aStart, bStart: 8 * bar, aBassSwap: swap, aEnd, bEnd: 8 * bar + (aEnd - aStart), pitch, tempoRatio: 1, doubleDrop: false, keyMatch,
          keyNote: keyMatch === 3 ? "Same key." : keyMatch === 0 ? "The keys clash: cut on the phrase rather than blend." : "A neighbour on the wheel: mixes cleanly.",
          steps: [
            { at: aStart - 30, action: `Set B's tempo to ${pitch >= 0 ? "+" : ""}${pitch.toFixed(1)}%`, detail: `So B plays at ${bpmOf(A).toFixed(1)} BPM, as A does. Cue it at 0:${String(Math.round(8 * bar)).padStart(2, "0")}.` },
            { at: aStart, action: "Start B", detail: "Bass down on B, then its volume up over 8 bars, highs first." },
            { at: swap, action: "Swap the bass", detail: "Low EQ down on A and up on B, on the downbeat." },
            { at: aEnd, action: "A is out", detail: "Fade A's channel down." },
          ],
        },
      };
    });
  },
});

export function installMock() {
  let n = 0;
  (window as unknown as Record<string, unknown>).__TAURI_INTERNALS__ = {
    metadata: { currentWindow: { label: "main" }, currentWebview: { label: "main", windowLabel: "main" } },
    convertFileSrc: (p: string) => p,
    transformCallback: () => ++n,
    invoke: async (cmd: string, args: Record<string, unknown>) => {
      if (cmd === "plugin:menu|new") return [++n, `mock-${n}`];
      // Dialogs: a yes/no asks through the browser's own confirm.
      if (cmd === "plugin:dialog|message") {
        const d = args as { title?: string; message?: string; buttons?: { OkCancelCustom?: [string, string] } | string };
        const yes = window.confirm(`${d.title ?? ""}\n\n${d.message ?? ""}`);
        const custom = typeof d.buttons === "object" ? d.buttons.OkCancelCustom : undefined;
        return yes ? (custom?.[0] ?? "Ok") : (custom?.[1] ?? "Cancel");
      }
      if (cmd.startsWith("plugin:")) return cmd.endsWith("listen") ? ++n : null;
      const h = handlers[cmd];
      if (!h) throw `mock: ${cmd} not available in the browser`;
      return structuredClone(await h(args ?? {}));
    },
  };
  (window as unknown as Record<string, unknown>).__TAURI_EVENT_PLUGIN_INTERNALS__ = { unregisterListener: () => {} };
  const q = new URLSearchParams(location.search);
  if (q.get("platform")) (window as unknown as Record<string, unknown>).__MOCK_PLATFORM__ = q.get("platform");
  if (q.get("theme")) settings.settings.theme = q.get("theme") as "light" | "dark";
}
