// Plays a track from the stick in the app: one audio element for the whole window.
import { useSyncExternalStore } from "react";
import { convertFileSrc } from "@tauri-apps/api/core";
import type { TrackItem } from "./api";

export interface PlayerState {
  track: TrackItem | null;
  playing: boolean;
  time: number;
  duration: number;
  error: string | null;
}

const audio = new Audio();
audio.preload = "auto";
let state: PlayerState = { track: null, playing: false, time: 0, duration: 0, error: null };
const subs = new Set<() => void>();
const set = (patch: Partial<PlayerState>) => {
  state = { ...state, ...patch };
  subs.forEach((f) => f());
};

audio.addEventListener("play", () => set({ playing: true, error: null }));
audio.addEventListener("pause", () => set({ playing: false }));
audio.addEventListener("ended", () => {
  set({ playing: false, time: 0 });
  // Go on with the next track in the list, as Music does.
  const next = neighbour(1);
  if (next) player.play(next);
});
audio.addEventListener("seeked", () => tickTime());

// The position, every frame while playing. Kept apart from the state above so
// a ticking clock re-renders only the play bar, not the track list.
const timeSubs = new Set<() => void>();
let shownTime = 0;
const tickTime = () => {
  shownTime = audio.currentTime;
  timeSubs.forEach((f) => f());
};
let raf = 0;
const loop = () => {
  tickTime();
  raf = audio.paused ? 0 : requestAnimationFrame(loop);
};
audio.addEventListener("play", () => {
  if (!raf) raf = requestAnimationFrame(loop);
});
audio.addEventListener("pause", tickTime);

// The list the track was played from, for Previous and Next.
let queue: TrackItem[] = [];
const neighbour = (d: number) => {
  const i = queue.findIndex((t) => t.id === state.track?.id);
  return i < 0 ? undefined : queue[i + d];
};
audio.addEventListener("loadedmetadata", () => set({ duration: audio.duration || state.track?.info.duration || 0 }));
audio.addEventListener("error", () => set({ playing: false, error: "This file won’t play here." }));

export const player = {
  play(t: TrackItem) {
    if (state.track?.id === t.id) {
      audio.paused ? audio.play().catch(() => {}) : audio.pause();
      return;
    }
    audio.src = convertFileSrc(t.path);
    shownTime = 0;
    set({ track: t, time: 0, duration: t.info.duration, error: null });
    audio.play().catch(() => {});
  },
  toggle() {
    if (!state.track) return;
    audio.paused ? audio.play().catch(() => {}) : audio.pause();
  },
  /** A seek while the knob is dragged: fast and approximate. */
  scrub(s: number) {
    const to = Math.max(0, Math.min(s, state.duration || s));
    if (typeof audio.fastSeek === "function") audio.fastSeek(to);
    else audio.currentTime = to;
  },
  seek(s: number) {
    audio.currentTime = Math.max(0, Math.min(s, state.duration || s));
  },
  setQueue(list: TrackItem[]) {
    queue = list;
  },
  canStep: (d: number) => !!neighbour(d),
  /** Previous restarts the track first, unless it has only just begun. */
  step(d: number) {
    if (d < 0 && audio.currentTime > 3) return player.seek(0);
    const t = neighbour(d);
    if (t) player.play(t);
  },
  stop() {
    audio.pause();
    audio.removeAttribute("src");
    set({ track: null, playing: false, time: 0, duration: 0 });
  },
};

export function usePlayer(): PlayerState {
  return useSyncExternalStore(
    (f) => {
      subs.add(f);
      return () => subs.delete(f);
    },
    () => state,
  );
}

/** The playing position in seconds, updated every frame while playing. */
export function usePlayerTime(): number {
  return useSyncExternalStore(
    (f) => {
      timeSubs.add(f);
      return () => timeSubs.delete(f);
    },
    () => shownTime,
  );
}
