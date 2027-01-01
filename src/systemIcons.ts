// Icons from the system: SF Symbols on macOS, Segoe Fluent Icons on Windows, the icon theme's
// symbolic icons on Linux. Icons the system lacks (and brand marks) keep the drawn SVG.
import { useSyncExternalStore } from "react";
import { invoke } from "@tauri-apps/api/core";

type Native = { sf?: string; fluent?: string; gtk?: string };

export const SYSTEM: Record<string, Native> = {
  drive: { sf: "externaldrive", fluent: "\uE88E", gtk: "drive-removable-media-symbolic" },
  tag: { sf: "tag", fluent: "\uE8EC", gtk: "tag-symbolic" },
  metronome: { sf: "metronome", fluent: "\uE916", gtk: "audio-x-generic-symbolic" },
  folder: { sf: "folder", fluent: "\uE8B7", gtk: "folder-symbolic" },
  music: { sf: "music.note", fluent: "\uEC4F", gtk: "audio-x-generic-symbolic" },
  list: { sf: "music.note.list", fluent: "\uE8FD", gtk: "view-list-symbolic" },
  check: { sf: "checkmark.circle", fluent: "\uE73E", gtk: "object-select-symbolic" },
  duplicate: { sf: "square.on.square", fluent: "\uE8C8", gtk: "edit-copy-symbolic" },
  alert: { sf: "exclamationmark.triangle", fluent: "\uE7BA", gtk: "dialog-warning-symbolic" },
  info: { sf: "info.circle", fluent: "\uE946", gtk: "dialog-information-symbolic" },
  warning: { sf: "exclamationmark.circle", fluent: "\uE783", gtk: "dialog-error-symbolic" },
  help: { sf: "questionmark.circle", fluent: "\uE897", gtk: "help-about-symbolic" },
  lock: { sf: "lock", fluent: "\uE72E", gtk: "changes-prevent-symbolic" },
  shield: { sf: "hand.raised", fluent: "\uEA18", gtk: "security-high-symbolic" },
  book: { sf: "book", fluent: "\uE82D", gtk: "accessories-dictionary-symbolic" },
  key: { sf: "key", fluent: "\uE192", gtk: "dialog-password-symbolic" },
  keyboard: { sf: "keyboard", fluent: "\uE765", gtk: "input-keyboard-symbolic" },
  globe: { sf: "globe", fluent: "\uE774", gtk: "web-browser-symbolic" },
  trash: { sf: "trash", fluent: "\uE74D", gtk: "user-trash-symbolic" },
  disc: { sf: "opticaldisc", fluent: "\uE958", gtk: "media-optical-symbolic" },
  arrowRight: { sf: "arrow.right", fluent: "\uE72A", gtk: "go-next-symbolic" },
  doc: { sf: "waveform", fluent: "\uE8A5", gtk: "text-x-generic-symbolic" },
  refresh: { sf: "arrow.clockwise", fluent: "\uE72C", gtk: "view-refresh-symbolic" },
  updown: { sf: "chevron.up.chevron.down", fluent: "\uE8CB", gtk: "pan-down-symbolic" },
  chevronDown: { sf: "chevron.down", fluent: "\uE70D", gtk: "pan-down-symbolic" },
  edit: { sf: "pencil", fluent: "\uE70F", gtk: "document-edit-symbolic" },
  wave: { sf: "waveform", fluent: "\uE9E9", gtk: "audio-volume-high-symbolic" },
  search: { sf: "magnifyingglass", fluent: "\uE721", gtk: "system-search-symbolic" },
  lookup: { sf: "text.magnifyingglass", fluent: "\uE721", gtk: "edit-find-symbolic" },
  sparkle: { sf: "sparkles", gtk: "starred-symbolic" },
  download: { sf: "arrow.down.circle", fluent: "\uE896", gtk: "folder-download-symbolic" },
  gear: { sf: "gearshape", fluent: "\uE713", gtk: "emblem-system-symbolic" },
  plus: { sf: "plus", fluent: "\uE710", gtk: "list-add-symbolic" },
  close: { sf: "xmark", fluent: "\uE711", gtk: "window-close-symbolic" },
  undo: { sf: "arrow.uturn.backward", fluent: "\uE7A7", gtk: "edit-undo-symbolic" },
  image: { sf: "photo", fluent: "\uE91B", gtk: "image-x-generic-symbolic" },
  link: { sf: "link", fluent: "\uE71B", gtk: "insert-link-symbolic" },
  chevron: { sf: "chevron.right", fluent: "\uE76C", gtk: "pan-end-symbolic" },
  convert: { sf: "arrow.left.arrow.right", fluent: "\uE8AB", gtk: "media-playlist-repeat-symbolic" },
  skip: { sf: "nosign", fluent: "\uE733", gtk: "action-unavailable-symbolic" },
  heart: { sf: "heart", fluent: "\uEB51", gtk: "emblem-favorite-symbolic" },
  heartFill: { sf: "heart.fill", fluent: "\uEB52", gtk: "emblem-favorite-symbolic" },
  seal: { sf: "checkmark.seal", fluent: "\uE930", gtk: "emblem-ok-symbolic" },
  chart: { sf: "chart.bar", gtk: "org.gnome.Settings-power-symbolic" },
  play: { sf: "play.fill", fluent: "\uE768", gtk: "media-playback-start-symbolic" },
  pause: { sf: "pause.fill", fluent: "\uE769", gtk: "media-playback-pause-symbolic" },
  previous: { sf: "backward.fill", fluent: "\uE892", gtk: "media-skip-backward-symbolic" },
  next: { sf: "forward.fill", fluent: "\uE893", gtk: "media-skip-forward-symbolic" },
  grid: { sf: "square.grid.2x2", fluent: "\uF0E2", gtk: "view-grid-symbolic" },
  rows: { sf: "list.bullet", fluent: "\uE8FD", gtk: "view-list-symbolic" },
  group: { sf: "square.grid.3x1.below.line.grid.1x2", fluent: "\uE8FD", gtk: "view-sort-ascending-symbolic" },
  volume: { sf: "speaker.wave.2", fluent: "\uE767", gtk: "audio-volume-medium-symbolic" },
  set: { sf: "chart.line.uptrend.xyaxis", fluent: "\uE9D2", gtk: "org.gnome.Settings-power-symbolic" },
  gig: { sf: "calendar", fluent: "\uE787", gtk: "x-office-calendar-symbolic" },
  smart: { sf: "line.3.horizontal.decrease.circle", fluent: "\uE71C", gtk: "view-filter-symbolic" },
  mix: { sf: "arrow.triangle.merge", fluent: "\uE8AB", gtk: "media-playlist-shuffle-symbolic" },
  repeat: { sf: "repeat", fluent: "\uE8EE", gtk: "media-playlist-repeat-symbolic" },
  share: { sf: "square.and.arrow.up", fluent: "\uE72D", gtk: "document-send-symbolic" },
  dot: {},
};

let urls: Record<string, string> = {};
let platform = "";
const subs = new Set<() => void>();

export async function loadSystemIcons(p: string) {
  platform = p;
  if (p === "windows") return emit();
  const names = Object.values(SYSTEM).map((n) => (p === "macos" ? n.sf : n.gtk)).filter((n): n is string => !!n);
  try {
    urls = await invoke<Record<string, string>>("system_icons", { names: [...new Set(names)], points: 16, weight: 4 }); // medium, as Finder's sidebar symbols
  } catch {
    urls = {};
  }
  emit();
}

function emit() {
  subs.forEach((f) => f());
}

const snapshot = () => urls;
const subscribe = (f: () => void) => {
  subs.add(f);
  return () => subs.delete(f);
};

/** Whether the Windows icon font is there (Windows 10 and 11 always have one). Without it, as in
 *  the preview on a Mac, the glyphs would show as empty boxes, so the drawn icons are used instead. */
let fluentFont: boolean | undefined;
function hasFluentFont(): boolean {
  if (fluentFont === undefined) {
    try {
      fluentFont = document.fonts.check('16px "Segoe Fluent Icons"') && document.fonts.check('16px "Segoe MDL2 Assets"') ? probeFont() : false;
    } catch {
      fluentFont = false;
    }
  }
  return fluentFont;
}
/** fonts.check is true for fonts it doesn't know at all, so measure a glyph against a fallback too. */
function probeFont(): boolean {
  const c = document.createElement("canvas").getContext("2d");
  if (!c) return true;
  const glyph = "\uE713";
  c.font = "32px monospace";
  const plain = c.measureText(glyph).width;
  c.font = '32px "Segoe Fluent Icons", "Segoe MDL2 Assets", monospace';
  return c.measureText(glyph).width !== plain;
}

/** The system's version of an icon: a mask image URL, a Fluent glyph, or null to draw our own. */
export function useSystemIcon(name: string): { mask?: string; glyph?: string } | null {
  const all = useSyncExternalStore(subscribe, snapshot);
  const n = SYSTEM[name];
  if (!n) return null;
  if (platform === "windows") return n.fluent && hasFluentFont() ? { glyph: n.fluent } : null;
  const key = platform === "macos" ? n.sf : n.gtk;
  return key && all[key] ? { mask: all[key] } : null;
}
