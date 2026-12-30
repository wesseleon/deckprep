// A two-deck preview of one transition: deck A and deck B, each with a bass EQ (a low shelf)
// and a fader, moved as the transition says. Time is told on A's clock.
import { convertFileSrc } from "@tauri-apps/api/core";
import { useSyncExternalStore } from "react";
import type { TrackItem, Transition } from "./api";
import { player } from "./player";

/** Bars of A played before B comes in and after A has left. */
export const LEAD_BARS = 8;
/** Where the low shelf sits, and how far down "bass cut" goes. */
const BASS_HZ = 180;
const BASS_CUT_DB = -30;
/** Smoothing of fader and EQ moves, seconds. */
const MOVE_TIME = 0.012;
/** How far B may drift from where it should be before it's nudged, seconds. */
const DRIFT = 0.03;

export interface MixState {
  playing: boolean;
  /** Seconds on A's timeline. */
  at: number;
  from: number;
  to: number;
  loop: boolean;
  error: string | null;
}

/** Fader (0–1) and bass (dB) of both decks at a moment on A's clock. */
export interface Levels {
  a: number;
  aBass: number;
  b: number;
  bBass: number;
}

const ramp = (x: number, from: number, to: number) => (to <= from ? (x >= to ? 1 : 0) : Math.min(1, Math.max(0, (x - from) / (to - from))));

/** How the decks sit at `x`, for a transition. Also drawn by the timeline. */
export function levels(t: Transition, x: number): Levels {
  const swapped = x >= t.aBassSwap;
  const cut = BASS_CUT_DB;
  if (x < t.aStart) return { a: 1, aBass: 0, b: 0, bBass: cut };
  if (t.doubleDrop) {
    // B rises with its bass cut, then both drops play; A's bass goes so they don't fight.
    return { a: x >= t.aEnd ? 0 : 1, aBass: swapped ? cut : 0, b: ramp(x, t.aStart, t.aBassSwap), bBass: swapped ? 0 : cut };
  }
  if (t.style === "dropSwap") {
    const out = x >= t.aEnd;
    return { a: out ? 0 : 1, aBass: 0, b: out ? 1 : 0.8 * ramp(x, t.aStart, t.aBassSwap), bBass: out ? 0 : cut };
  }
  // Blend and rolling: B up (rolling twice as fast), bass swapped on the downbeat, A down to its exit.
  const rise = t.style === "rolling" ? (t.aBassSwap - t.aStart) / 2 : t.aBassSwap - t.aStart;
  return { a: swapped ? 1 - ramp(x, t.aBassSwap, t.aEnd) : 1, aBass: swapped ? cut : 0, b: ramp(x, t.aStart, t.aStart + rise), bBass: swapped ? 0 : cut };
}

interface Deck {
  el: HTMLAudioElement;
  gain: GainNode | null;
  bass: BiquadFilterNode | null;
}

let ctx: AudioContext | null = null;
let decks: [Deck, Deck] | null = null;
let current: { t: Transition; rate: number } | null = null;
let state: MixState = { playing: false, at: 0, from: 0, to: 0, loop: true, error: null };
const subs = new Set<() => void>();
const set = (s: Partial<MixState>) => {
  state = { ...state, ...s };
  subs.forEach((f) => f());
};
let frame = 0;

function deck(): Deck {
  const el = new Audio();
  el.crossOrigin = "anonymous";
  el.preload = "auto";
  (el as HTMLAudioElement & { preservesPitch: boolean }).preservesPitch = true; // as Master Tempo on a CDJ
  el.addEventListener("error", () => set({ playing: false, error: "One of these files won’t play here." }));
  return { el, gain: null, bass: null };
}

/** Routes both decks through Web Audio. Without it the faders still work, the EQ doesn't. */
function wire() {
  if (!decks || ctx) return;
  try {
    ctx = new AudioContext();
    for (const d of decks) {
      const src = ctx.createMediaElementSource(d.el);
      d.bass = ctx.createBiquadFilter();
      d.bass.type = "lowshelf";
      d.bass.frequency.value = BASS_HZ;
      d.gain = ctx.createGain();
      src.connect(d.bass).connect(d.gain).connect(ctx.destination);
    }
  } catch {
    ctx = null;
  }
}

function apply(x: number) {
  if (!decks || !current) return;
  const l = levels(current.t, x);
  const now = ctx?.currentTime ?? 0;
  const put = (d: Deck, gain: number, bass: number) => {
    if (d.gain && d.bass) {
      d.gain.gain.setTargetAtTime(gain, now, MOVE_TIME);
      d.bass.gain.setTargetAtTime(bass, now, MOVE_TIME);
    } else d.el.volume = gain;
  };
  put(decks[0], l.a, l.aBass);
  put(decks[1], l.b, l.bBass);
}

/** Where B should be when A is at `x`. */
const bAt = (x: number) => (current ? current.t.bStart + (x - current.t.aStart) * current.rate : 0);

function tick() {
  if (!decks || !current || !state.playing) return;
  const [a, b] = decks;
  const x = a.el.currentTime;
  if (x >= state.to) {
    if (state.loop) {
      mixer.seek(state.from);
      frame = requestAnimationFrame(tick);
    } else mixer.stop();
    return;
  }
  if (x >= current.t.aStart) {
    const want = bAt(x);
    if (b.el.paused) {
      b.el.currentTime = want;
      b.el.play().catch(() => {});
    } else {
      // Small drift: bend B's tempo a touch. Large: jump.
      const err = want - b.el.currentTime;
      if (Math.abs(err) > 0.25) b.el.currentTime = want;
      else b.el.playbackRate = current.rate * (Math.abs(err) > DRIFT ? 1 + Math.max(-0.02, Math.min(0.02, err * 0.5)) : 1);
    }
  } else if (!b.el.paused) b.el.pause();
  apply(x);
  set({ at: x });
  frame = requestAnimationFrame(tick);
}

export const mixer = {
  /** Gets both tracks ready for this transition. `barA` is one bar of A, seconds. */
  load(a: TrackItem, b: TrackItem, t: Transition, barA: number) {
    mixer.stop();
    decks ??= [deck(), deck()];
    const from = Math.max(0, t.aStart - LEAD_BARS * barA);
    const to = Math.min(a.info.duration || t.aEnd + LEAD_BARS * barA, t.aEnd + LEAD_BARS * barA);
    const rate = 1 + t.pitch / 100;
    const [da, db] = decks;
    const srcA = convertFileSrc(a.path), srcB = convertFileSrc(b.path);
    if (da.el.src !== srcA) da.el.src = srcA;
    if (db.el.src !== srcB) db.el.src = srcB;
    db.el.playbackRate = rate;
    current = { t, rate };
    da.el.currentTime = from;
    db.el.currentTime = t.bStart;
    set({ at: from, from, to, error: null, playing: false });
    apply(from);
  },
  play() {
    if (!decks || !current) return;
    player.pause();
    wire();
    ctx?.resume().catch(() => {});
    const [a] = decks;
    if (a.el.currentTime >= state.to || a.el.currentTime < state.from) a.el.currentTime = state.from;
    a.el.play().then(
      () => {
        set({ playing: true, error: null });
        cancelAnimationFrame(frame);
        frame = requestAnimationFrame(tick);
      },
      () => set({ playing: false, error: "This file won’t play here." }),
    );
  },
  pause() {
    cancelAnimationFrame(frame);
    decks?.forEach((d) => d.el.pause());
    set({ playing: false });
  },
  toggle() {
    state.playing ? mixer.pause() : mixer.play();
  },
  stop() {
    mixer.pause();
    if (decks && current) {
      decks[0].el.currentTime = state.from;
      decks[1].el.currentTime = current.t.bStart;
      apply(state.from);
    }
    set({ at: state.from });
  },
  /** Jumps to a moment on A's clock; B follows. */
  seek(x: number) {
    if (!decks || !current) return;
    const to = Math.max(state.from, Math.min(x, state.to));
    decks[0].el.currentTime = to;
    if (to >= current.t.aStart) decks[1].el.currentTime = bAt(to);
    else {
      decks[1].el.pause();
      decks[1].el.currentTime = current.t.bStart;
    }
    apply(to);
    set({ at: to });
  },
  setLoop(loop: boolean) {
    set({ loop });
  },
  /** Leaves the preview: both decks stop and let go of their files. */
  close() {
    mixer.pause();
    decks?.forEach((d) => {
      d.el.removeAttribute("src");
      d.el.load();
    });
    current = null;
  },
};

export function useMixer(): MixState {
  return useSyncExternalStore(
    (f) => {
      subs.add(f);
      return () => subs.delete(f);
    },
    () => state,
  );
}
