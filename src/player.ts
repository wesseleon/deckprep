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
  /** While a quick check runs: which spot of how many. */
  checking?: { at: number; of: number } | null;
}

const audio = new Audio();
const quick = { cancel: () => {} };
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
  // Go on with the next track in the list, as Music does; in a set, from its first cue.
  const next = neighbour(1);
  if (next) setMode ? player.playFrom(next, firstCue(next)) : player.play(next);
  else setMode = false;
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
// Playing a set: each next track starts at its first cue, where a DJ would bring it in.
let setMode = false;
let setList: TrackItem[] = [];
/** Where a track comes in: its first cue (hot or memory), else the start. */
const firstCue = (t: TrackItem) => {
  const ms = (t.cues ?? []).map((c) => c.ms).filter((m) => m > 0);
  return ms.length ? Math.min(...ms) / 1000 : 0;
};
const neighbour = (d: number) => {
  const list = setMode ? setList : queue;
  const i = list.findIndex((t) => t.id === state.track?.id);
  return i < 0 ? undefined : list[i + d];
};
audio.addEventListener("loadedmetadata", () => set({ duration: audio.duration || state.track?.info.duration || 0 }));
audio.addEventListener("error", () => set({ playing: false, error: "This file won’t play here." }));

export const player = {
  play(t: TrackItem) {
    // Playing something outside the set ends it.
    if (setMode && !setList.some((x) => x.id === t.id)) setMode = false;
    if (state.track?.id === t.id) {
      audio.paused ? audio.play().catch(() => {}) : audio.pause();
      return;
    }
    audio.src = convertFileSrc(t.path);
    shownTime = 0;
    set({ track: t, time: 0, duration: t.info.duration, error: null });
    audio.play().catch(() => {});
  },
  /** Pauses without letting go of the track, as when the mix preview starts. */
  pause() {
    audio.pause();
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
  /** Plays a playlist in order, each track from its first cue. */
  playSet(list: TrackItem[]) {
    if (!list.length) return;
    setList = list;
    setMode = true;
    player.playFrom(list[0], firstCue(list[0]));
  },
  canStep: (d: number) => !!neighbour(d),
  /** Previous restarts the track first, unless it has only just begun. */
  step(d: number) {
    if (d < 0 && audio.currentTime > 3) return player.seek(0);
    const t = neighbour(d);
    if (t) setMode ? player.playFrom(t, firstCue(t)) : player.play(t);
  },
  /** The id of the loaded track, if any. */
  loadedId: () => state.track?.id ?? null,
  /** The playhead in seconds, if this track is the one loaded. */
  positionOf(id: string): number | null {
    return state.track?.id === id ? audio.currentTime : null;
  },
  /** Plays the track from a point, loading it first when another one is loaded. */
  playFrom(t: TrackItem, s: number) {
    if (state.track?.id === t.id) {
      player.seek(s);
      if (audio.paused) audio.play().catch(() => {});
      return;
    }
    player.play(t);
    audio.addEventListener("loadedmetadata", () => player.seek(s), { once: true });
  },
  /**
   * Quick check: plays `seconds` from each point in turn (the hot cues, or spots through
   * the track), to hear a track's sections without listening all the way through.
   * Stops at the end, or as soon as something else is played or the playhead is moved.
   */
  quickCheck(t: TrackItem, points: number[], seconds = 6) {
    quick.cancel();
    const list = points.length ? [...points].sort((a, b) => a - b) : [0.1, 0.3, 0.5, 0.7, 0.9].map((f) => f * (t.info.duration || 0));
    let i = 0;
    let timer = 0;
    let expected = -1;
    const next = () => {
      if (i >= list.length || state.track?.id !== t.id) return quick.cancel();
      expected = list[i++];
      set({ checking: { at: i, of: list.length } });
      player.playFrom(t, expected);
      timer = window.setTimeout(next, seconds * 1000);
    };
    // Moving the playhead by hand ends the check.
    const watch = window.setInterval(() => {
      if (expected < 0 || state.track?.id !== t.id) return;
      const ahead = audio.currentTime - expected;
      if (ahead < -1 || ahead > seconds + 2) quick.cancel();
    }, 500);
    quick.cancel = () => {
      window.clearTimeout(timer);
      window.clearInterval(watch);
      quick.cancel = () => {};
      if (state.checking) set({ checking: null });
    };
    next();
  },
  stopQuickCheck: () => quick.cancel(),
  stop() {
    quick.cancel();
    setMode = false;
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
