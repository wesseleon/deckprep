import { useEffect, useMemo, type KeyboardEvent } from "react";
import { formatDuration, type Handover, type MixStyle, type TrackItem } from "../../api";
import { levels, LEAD_BARS, mixer, useMixer } from "../../mixer";
import { usePlayer } from "../../player";
import { decodeWaveform, useWaveform } from "../../waveform";
import { Button, Icon, Toggle } from "../atoms";

const STYLES: { id: MixStyle; label: string; about: string }[] = [
  { id: "blend", label: "Blend", about: "32 bars of both tracks, the bass swapped halfway. For long, smooth changes." },
  { id: "rolling", label: "Rolling", about: "16 bars: B rolls in on its highs, then the bass swaps on the downbeat." },
  { id: "dropSwap", label: "Drop Swap", about: "A cut on the phrase: B’s drop lands as A leaves. Good when keys or tempos are far apart." },
];

export const STYLE_NAME: Record<MixStyle, string> = { blend: "Blend", rolling: "Rolling", dropSwap: "Drop Swap" };

const bpmOf = (t: TrackItem) => t.proposed.bpm ?? t.analysis?.bpm ?? 0;
const isDnb = (bpm: number) => bpm >= 160 && bpm <= 185;

/** The timeline's width in viewBox units; lanes are drawn in these. */
const W = 1000;
const LANE = 44;
const GAP = 10;
/** Height of the bass strip under each lane's waveform. */
const BASS = 5;
/** Columns in a track's waveform data. */
const COLS = 400;

/** "Cue B", "Cut A": the deck letters in a step as small deck badges. */
function withDecks(text: string) {
  return text.split(/\b([AB])\b/).map((part, i) =>
    part === "A" || part === "B" ? (
      <span key={i} className={`deck-badge deck-badge--${part.toLowerCase()}`}>{part}</span>
    ) : (
      part
    ),
  );
}
const SAMPLES = 240;

/** Step-by-step moves for one transition, with a two-deck preview you can play and repeat. */
export function MixTutor({ a, b, handover, onStyle, doubleDrop, onDoubleDrop }: { a: TrackItem; b: TrackItem; handover: Handover; onStyle: (s: MixStyle) => void; doubleDrop: boolean; onDoubleDrop: (on: boolean) => void }) {
  const t = handover.transition;
  const bar = bpmOf(a) > 0 ? 240 / bpmOf(a) : 2;
  const mix = useMixer();
  const waveA = useWaveform(a);
  const waveB = useWaveform(b);
  const main = usePlayer();

  useEffect(() => {
    mixer.load(a, b, t, bar);
  }, [a.path, b.path, t.aStart, t.bStart, t.aBassSwap, t.aEnd, t.style, t.doubleDrop]);
  useEffect(() => () => mixer.close(), []);
  // The main player taking over stops the preview.
  useEffect(() => {
    if (main.playing) mixer.pause();
  }, [main.playing]);

  const span = Math.max(1, mix.to - mix.from);
  const x = (s: number) => ((s - mix.from) / span) * W;
  const lanes = useMemo(() => {
    const pts = Array.from({ length: SAMPLES + 1 }, (_, i) => {
      const s = mix.from + (span * i) / SAMPLES;
      return { s, l: levels(t, s) };
    });
    // Each lane: the fader as an area from the lane's foot, the bass as a band along the foot.
    const area = (lane: number, v: (l: ReturnType<typeof levels>) => number) => {
      const foot = lane * (LANE + GAP) + LANE;
      return `M0 ${foot} ` + pts.map((p) => `L${x(p.s).toFixed(1)} ${(foot - v(p.l) * LANE).toFixed(1)}`).join(" ") + ` L${W} ${foot} Z`;
    };
    const bass = (lane: number, on: (l: ReturnType<typeof levels>) => boolean) => {
      const foot = lane * (LANE + GAP) + LANE;
      const runs: string[] = [];
      let start: number | null = null;
      pts.forEach((p, i) => {
        const yes = on(p.l);
        if (yes && start === null) start = p.s;
        if ((!yes || i === pts.length - 1) && start !== null) {
          runs.push(`M${x(start).toFixed(1)} ${foot - BASS}H${x(p.s).toFixed(1)}V${foot}H${x(start).toFixed(1)}Z`);
          start = null;
        }
      });
      return runs.join(" ");
    };
    // Each deck's waveform, mirrored in its lane: once as a ghost at full size, once scaled by
    // its fader, so a fade reads as the waveform shrinking. B's time follows its pitch.
    const wave = (lane: number, b64: string, dur: number, deckAt: (s: number) => number | null, level: (l: ReturnType<typeof levels>) => number) => {
      if (!b64 || dur <= 0) return { ghost: "", live: "" };
      const cols = decodeWaveform(b64);
      const mid = lane * (LANE + GAP) + (LANE - BASS) / 2;
      const half = (LANE - BASS) / 2 - 1;
      const step = W / SAMPLES;
      let ghost = "";
      let live = "";
      pts.forEach((p, i) => {
        const at = deckAt(p.s);
        if (at === null || at < 0 || at > dur) return;
        const c = Math.min(COLS - 1, Math.floor((at / dur) * COLS));
        const v = Math.max(cols[c * 3], cols[c * 3 + 1] * 0.9, cols[c * 3 + 2] * 0.7) / 255;
        const x0 = (i * step).toFixed(1);
        const w = (step * 0.8).toFixed(1);
        const h = Math.max(0.6, v * half);
        ghost += `M${x0} ${(mid - h).toFixed(1)}h${w}v${(h * 2).toFixed(1)}h-${w}Z`;
        const lh = h * level(p.l);
        if (lh > 0.3) live += `M${x0} ${(mid - lh).toFixed(1)}h${w}v${(lh * 2).toFixed(1)}h-${w}Z`;
      });
      return { ghost, live };
    };
    const durA = a.analysis?.duration ?? a.info.duration;
    const durB = b.analysis?.duration ?? b.info.duration;
    return {
      waveA: wave(0, waveA, durA, (s) => s, (l) => l.a),
      waveB: wave(1, waveB, durB, (s) => (s < t.aStart ? null : t.bStart + (s - t.aStart) * (1 + t.pitch / 100)), (l) => l.b),
      a: area(0, (l) => l.a),
      b: area(1, (l) => l.b),
      aBass: bass(0, (l) => l.a > 0.01 && l.aBass > -1),
      bBass: bass(1, (l) => l.b > 0.01 && l.bBass > -1),
    };
  }, [t, mix.from, mix.to, waveA, waveB]);

  const phrases = useMemo(() => {
    const out: number[] = [];
    for (let s = t.aStart; s <= mix.to; s += 8 * bar) out.push(s);
    for (let s = t.aStart - 8 * bar; s >= mix.from; s -= 8 * bar) out.push(s);
    return out;
  }, [t.aStart, bar, mix.from, mix.to]);

  const marks = [
    { at: t.aStart, label: "B in" },
    { at: t.aBassSwap, label: t.doubleDrop ? "Drop" : "Bass" },
    { at: t.aEnd, label: "A out" },
  ].filter((m, i, all) => all.findIndex((n) => Math.abs(n.at - m.at) < 0.5) === i);
  const current = t.steps.reduce((c, s, i) => (mix.at >= s.at - 0.05 ? i : c), -1);
  const dnb = isDnb(bpmOf(a)) && isDnb(bpmOf(b) * t.tempoRatio);
  const style = STYLES.find((s) => s.id === t.style)!;
  const height = 2 * LANE + GAP;
  const seekKey = (e: KeyboardEvent) => {
    if (e.key === "ArrowLeft") mixer.seek(mix.at - bar);
    else if (e.key === "ArrowRight") mixer.seek(mix.at + bar);
    else return;
    e.preventDefault();
  };

  return (
    <div className="tutor">
      <div className="tutor__head">
        <div className="segmented segmented--text" role="radiogroup" aria-label="Mix style">
          {STYLES.map((s) => (
            <button key={s.id} type="button" role="radio" aria-checked={t.style === s.id} className={t.style === s.id ? "segmented__item segmented__item--on" : "segmented__item"} onClick={() => onStyle(s.id)}>
              {s.label}
            </button>
          ))}
        </div>
        {dnb && (
          <Toggle checked={doubleDrop} onChange={onDoubleDrop}>
            Double Drop
          </Toggle>
        )}
      </div>
      <p className="tutor__about">
        {dnb ? "Drum & bass: drop to drop, the bass swapped on the drop." : style.about}
        {handover.suggested !== t.style && ` Deckprep would pick ${STYLE_NAME[handover.suggested]} here.`}
      </p>
      <dl className="tutor__facts">
        <div>
          <dt>Tempo</dt>
          <dd>{Math.abs(t.pitch) < 0.05 ? "Same tempo" : `B ${t.pitch > 0 ? "+" : "−"}${Math.abs(t.pitch).toFixed(1)}%`}{t.tempoRatio !== 1 && ` · ${t.tempoRatio === 2 ? "half time" : "double time"}`}</dd>
        </div>
        <div>
          <dt>Keys</dt>
          <dd className={t.keyMatch === 0 ? "tutor__clash" : undefined}>
            {t.keyMatch === 0 && <Icon name="alert" small />}
            {t.keyNote}
          </dd>
        </div>
        <div>
          <dt>Length</dt>
          <dd>{t.bars} bars · {formatDuration(t.aEnd - t.aStart)}</dd>
        </div>
      </dl>

      <div className="tutor__timeline">
        <span className="tutor__lane-names" aria-hidden>
          <span className="deck-badge deck-badge--a deck-badge--large">A</span>
          <span className="deck-badge deck-badge--b deck-badge--large">B</span>
        </span>
        <div className="tutor__lane-wrap">
        <span className="tutor__deck-title tutor__deck-title--a">{a.proposed.title || a.fileName}<span> · {a.proposed.artist}</span></span>
        <span className="tutor__deck-title tutor__deck-title--b">{b.proposed.title || b.fileName}<span> · {b.proposed.artist}</span></span>
        <svg
          className="tutor__lanes"
          viewBox={`0 0 ${W} ${height}`}
          preserveAspectRatio="none"
          role="slider"
          tabIndex={0}
          aria-label="Position in the mix"
          aria-valuemin={0}
          aria-valuemax={Math.round(span)}
          aria-valuenow={Math.round(mix.at - mix.from)}
          aria-valuetext={`A at ${formatDuration(mix.at)}`}
          onKeyDown={seekKey}
          onPointerDown={(e) => {
            const r = e.currentTarget.getBoundingClientRect();
            mixer.seek(mix.from + ((e.clientX - r.left) / r.width) * span);
          }}
        >
          {phrases.map((s) => (
            <line key={s} className="tutor__phrase" x1={x(s)} x2={x(s)} y1={0} y2={height} vectorEffect="non-scaling-stroke" />
          ))}
          {lanes.waveA.ghost || lanes.waveB.ghost ? (
            <>
              <path className="tutor__ghost tutor__ghost--a" d={lanes.waveA.ghost} />
              <path className="tutor__ghost tutor__ghost--b" d={lanes.waveB.ghost} />
              <path className="tutor__wave tutor__wave--a" d={lanes.waveA.live} />
              <path className="tutor__wave tutor__wave--b" d={lanes.waveB.live} />
            </>
          ) : (
            <>
              <path className="tutor__fader tutor__fader--a" d={lanes.a} />
              <path className="tutor__fader tutor__fader--b" d={lanes.b} />
            </>
          )}
          <path className="tutor__bass tutor__bass--a" d={lanes.aBass} />
          <path className="tutor__bass tutor__bass--b" d={lanes.bBass} />
          {marks.map((m) => (
            <line key={m.label} className="tutor__mark" x1={x(m.at)} x2={x(m.at)} y1={0} y2={height} vectorEffect="non-scaling-stroke" />
          ))}
          <line className="tutor__playhead" x1={x(mix.at)} x2={x(mix.at)} y1={0} y2={height} vectorEffect="non-scaling-stroke" />
        </svg>
        </div>
        <div className="tutor__marks" aria-hidden>
          {marks.map((m) => (
            <span key={m.label} style={{ left: `${(x(m.at) / W) * 100}%` }}>
              {m.label} {formatDuration(m.at)}
            </span>
          ))}
        </div>
      </div>
      <p className="tutor__legend">
        Each deck’s waveform shrinks as its fader comes down; the strip under it shows when its bass is in. Lines mark every 8 bars. Times are on A. Starts {LEAD_BARS} bars before B comes in.
      </p>

      <div className="tutor__transport">
        <Button variant="primary" icon={mix.playing ? "pause" : "play"} onClick={() => mixer.toggle()}>
          {mix.playing ? "Pause" : "Play Mix"}
        </Button>
        <Button variant="plain" icon="previous" onClick={() => mixer.seek(mix.from)} aria-label="Back to the start" title="Back to the start" />
        <button type="button" className={mix.loop ? "tutor__repeat tutor__repeat--on" : "tutor__repeat"} aria-pressed={mix.loop} onClick={() => mixer.setLoop(!mix.loop)} title="Repeat this transition">
          <Icon name="repeat" />
          <span>Repeat</span>
        </button>
        <span className="tutor__clock">
          <span className="deck-badge deck-badge--a">A</span> {formatDuration(mix.at)}
          {mix.at >= t.aStart && (
            <>
              {"  "}
              <span className="deck-badge deck-badge--b">B</span> {formatDuration(t.bStart + (mix.at - t.aStart) * (1 + t.pitch / 100))}
            </>
          )}
        </span>
        {mix.error && <span className="tutor__error">{mix.error}</span>}
      </div>

      <ol className="tutor__steps">
        {t.steps.map((s, i) => (
          <li key={i}>
            <button type="button" className={i === current ? "tutor__step tutor__step--now" : "tutor__step"} onClick={() => mixer.seek(s.at - 2 * bar)} title="Play from just before this move">
              <span className="tutor__step-time">{formatDuration(s.at)}</span>
              <span className="tutor__step-text">
                <span className="tutor__step-action">{withDecks(s.action)}</span>
                <span className="tutor__step-detail">{s.detail}</span>
              </span>
            </button>
          </li>
        ))}
      </ol>
    </div>
  );
}
