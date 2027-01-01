import { naturalCompare } from "./text";
import { needOf, type LibraryView, type TrackItem } from "./api";
import { qualityIssues } from "./quality";

export type Filter = { kind: "all" | "process" | "pending" | "ready" | "problems" | "duplicates" | "favorites" | "samples" | "quality" | "stats" | "noGenre" | "noCover" } | { kind: "playlist" | "set" | "gig" | "crate"; id: string } | { kind: "folder"; path: string };

/** A track's folder, as "A/B" with forward slashes and no leading slash. */
export const folderOf = (t: TrackItem) => t.folder.replace(/\\/g, "/").replace(/^\/+|\/+$/g, "");

export const hasProblem = (t: TrackItem) => !!t.error || !!t.fixExtension || !t.proposed.title.trim() || !t.proposed.artist.trim();

/** A title or artist reduced to what makes it the same song: no case, accents, featured artists,
 *  "Original Mix" or punctuation. Other mix names stay, so an extended mix and a radio edit differ. */
function norm(s: string) {
  return s
    .normalize("NFKD")
    .replace(/[\u0300-\u036f]/g, "")
    .toLowerCase()
    .replace(/[([]\s*(original( mix)?|original version|explicit|clean)\s*[)\]]/g, "")
    .replace(/\s+-\s+original mix\s*$/g, "")
    .replace(/[([]?\s*\b(feat|ft|featuring)\b\.?[^)\]]*[)\]]?/g, "")
    .replace(/[^\p{L}\p{N}]+/gu, "");
}

/** Tracks whose length is this close count as the same recording. */
const SAME_LENGTH = 3;

let dupCache: { tracks: TrackItem[]; sets: Map<string, string> } | null = null;

/** Every track that has a duplicate, with the name of its set ("Artist – Title").
 *  Same artist and title (as norm reads them) and nearly the same length. */
export function duplicates(tracks: TrackItem[]): Map<string, string> {
  if (dupCache?.tracks === tracks) return dupCache.sets;
  const byName = new Map<string, TrackItem[]>();
  for (const t of tracks) {
    const title = norm(t.proposed.title), artist = norm(t.proposed.artist);
    const k = title ? `${artist}|${title}` : `file|${norm(t.fileName.replace(/\.[^.]+$/, ""))}`;
    if (k === "file|") continue;
    byName.set(k, [...(byName.get(k) ?? []), t]);
  }
  const sets = new Map<string, string>();
  for (const list of byName.values()) {
    if (list.length < 2) continue;
    const sorted = [...list].sort((a, b) => a.info.duration - b.info.duration);
    let run: TrackItem[] = [sorted[0]];
    const close = () => {
      if (run.length > 1) {
        const t = run[0];
        const name = t.proposed.title ? `${t.proposed.artist || "Unknown Artist"} – ${t.proposed.title}` : t.fileName;
        for (const x of run) sets.set(x.id, name);
      }
    };
    for (const t of sorted.slice(1)) {
      if (t.info.duration - run[run.length - 1].info.duration <= SAME_LENGTH) run.push(t);
      else {
        close();
        run = [t];
      }
    }
    close();
  }
  dupCache = { tracks, sets };
  return sets;
}

export function matches(t: TrackItem, f: Filter, lib: LibraryView): boolean {
  switch (f.kind) {
    case "all":
      return !t.sample;
    case "samples":
      return !!t.sample;
    case "process":
      return needOf(t) === "process";
    case "pending":
      return needOf(t) === "pending";
    case "ready":
      return needOf(t) === "ready" && !t.skip;
    case "problems":
      return hasProblem(t);
    case "duplicates":
      return duplicates(lib.tracks).has(t.id);
    case "noGenre":
      return !t.proposed.genre.trim();
    case "noCover":
      return !t.proposedArt && !t.currentArt;
    case "favorites":
      return t.favorite && !t.sample;
    case "quality":
      return qualityIssues(t).length > 0;
    case "stats":
      return true;
    case "playlist":
      return lib.playlists.find((p) => p.id === f.id)?.trackIds.includes(t.id) ?? false;
    // Sets, gigs and smart crates come from the planner: App works these out.
    case "set":
    case "gig":
    case "crate":
      return false;
    case "folder": {
      const d = folderOf(t);
      return d === f.path || d.startsWith(f.path + "/");
    }
  }
}

export function search(t: TrackItem, q: string) {
  if (!q) return true;
  const hay = [t.proposed.title, t.proposed.artist, t.proposed.album, t.proposed.genre, t.fileName].join(" ").toLowerCase();
  return q
    .toLowerCase()
    .split(/\s+/)
    .every((w) => hay.includes(w));
}

export type ViewMode = "icons" | "list";
/** "duplicate" is not offered in the menu: the Duplicates list always groups by it. */
export type GroupBy = "none" | "folder" | "artist" | "album" | "genre" | "key" | "status" | "format" | "duplicate";

export const GROUPS: { id: GroupBy; label: string }[] = [
  { id: "none", label: "None" },
  { id: "folder", label: "Folder" },
  { id: "artist", label: "Artist" },
  { id: "album", label: "Album" },
  { id: "genre", label: "Genre" },
  { id: "key", label: "Key" },
  { id: "status", label: "Status" },
  { id: "format", label: "Format" },
];

const STATUS_GROUP = { process: "Needs Processing", pending: "Changes to Write", ready: "Ready" } as const;

/** The section a track falls in when grouped. */
export function groupOf(t: TrackItem, g: GroupBy): string {
  switch (g) {
    case "none":
      return "";
    case "folder":
      return folderOf(t) || "Top Level";
    case "artist":
      return t.proposed.albumArtist || t.proposed.artist || "No Artist";
    case "album":
      return t.proposed.album || "No Album";
    case "genre":
      return t.proposed.genre || "No Genre";
    case "key":
      return t.proposed.key || "No Key";
    case "status":
      return t.skip ? "Left Out" : STATUS_GROUP[needOf(t)];
    case "format":
      return (t.info.format || "other").toUpperCase();
    case "duplicate":
      return dupCache?.sets.get(t.id) ?? "";
  }
}

/** Tracks in sections, sections in name order (keys in Camelot order). */
export function grouped(tracks: TrackItem[], g: GroupBy): { name: string; tracks: TrackItem[] }[] {
  if (g === "none") return [{ name: "", tracks }];
  const by = new Map<string, TrackItem[]>();
  for (const t of tracks) {
    const k = groupOf(t, g);
    by.set(k, [...(by.get(k) ?? []), t]);
  }
  return [...by.entries()].sort(([a], [b]) => naturalCompare(a, b)).map(([name, tracks]) => ({ name, tracks }));
}

/** The folder tree under the library, for the sidebar and column view. */
export interface FolderNode {
  name: string;
  path: string;
  count: number;
  children: FolderNode[];
}

export function folderTree(tracks: TrackItem[]): FolderNode[] {
  const root: FolderNode = { name: "", path: "", count: 0, children: [] };
  for (const t of tracks) {
    let node = root;
    const parts = folderOf(t).split("/").filter(Boolean);
    let path = "";
    for (const p of parts) {
      path = path ? `${path}/${p}` : p;
      let next = node.children.find((c) => c.name === p);
      if (!next) {
        next = { name: p, path, count: 0, children: [] };
        node.children.push(next);
      }
      next.count++;
      node = next;
    }
  }
  const sort = (n: FolderNode) => {
    n.children.sort((a, b) => naturalCompare(a.name, b.name));
    n.children.forEach(sort);
  };
  sort(root);
  // A stick keeps its music under Contents: show what's inside it.
  return root.children.length === 1 && /^contents$/i.test(root.children[0].name) ? root.children[0].children : root.children;
}

/** The library views the sidebar's Tracks section can list, in order. */
export const LIBRARY_VIEWS = [
  { kind: "all", label: "All Tracks", icon: "music" },
  { kind: "process", label: "Needs Processing", icon: "wave" },
  { kind: "pending", label: "Changes to Write", icon: "edit" },
  { kind: "ready", label: "Ready", icon: "check" },
  { kind: "problems", label: "Needs a Look", icon: "alert" },
  { kind: "duplicates", label: "Duplicates", icon: "duplicate" },
  { kind: "quality", label: "Quality Check", icon: "seal" },
  { kind: "favorites", label: "Favourites", icon: "heart" },
  { kind: "samples", label: "Samples", icon: "volume" },
  { kind: "stats", label: "Stats", icon: "chart" },
] as const;

export type LibraryViewKind = (typeof LIBRARY_VIEWS)[number]["kind"];

/** Left out of the sidebar until the user adds them; the Tracks menu (and the View menu on macOS) still has them. */
export const SIDEBAR_HIDDEN_BY_DEFAULT: LibraryViewKind[] = ["ready", "duplicates", "stats"];
