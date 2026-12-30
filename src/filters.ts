import { needOf, type LibraryView, type TrackItem } from "./api";

export type Filter = { kind: "all" | "process" | "pending" | "ready" | "problems" } | { kind: "playlist"; id: string } | { kind: "folder"; path: string };

/** A track's folder, as "A/B" with forward slashes and no leading slash. */
export const folderOf = (t: TrackItem) => t.folder.replace(/\\/g, "/").replace(/^\/+|\/+$/g, "");

export const hasProblem = (t: TrackItem) => !!t.error || !!t.fixExtension || !t.proposed.title.trim() || !t.proposed.artist.trim();

export function matches(t: TrackItem, f: Filter, lib: LibraryView): boolean {
  switch (f.kind) {
    case "all":
      return true;
    case "process":
      return needOf(t) === "process";
    case "pending":
      return needOf(t) === "pending";
    case "ready":
      return needOf(t) === "ready" && !t.skip;
    case "problems":
      return hasProblem(t);
    case "playlist":
      return lib.playlists.find((p) => p.id === f.id)?.trackIds.includes(t.id) ?? false;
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

export type ViewMode = "icons" | "list" | "columns" | "gallery";
export type GroupBy = "none" | "folder" | "artist" | "album" | "genre" | "key" | "status" | "format";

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
  return [...by.entries()].sort(([a], [b]) => a.localeCompare(b, undefined, { numeric: true, sensitivity: "base" })).map(([name, tracks]) => ({ name, tracks }));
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
    n.children.sort((a, b) => a.name.localeCompare(b.name, undefined, { numeric: true, sensitivity: "base" }));
    n.children.forEach(sort);
  };
  sort(root);
  // A stick keeps its music under Contents: show what's inside it.
  return root.children.length === 1 && /^contents$/i.test(root.children[0].name) ? root.children[0].children : root.children;
}
