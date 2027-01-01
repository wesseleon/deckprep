import { useMemo, useState, type CSSProperties, type FocusEvent, type PointerEvent } from "react";
import { CAMELOT, keyLabel, type Settings, type TrackItem } from "../../api";
import { libraryHealth } from "../../cleanup";
import type { Filter } from "../../filters";
import { median, qualityChecked, qualityIssues } from "../../quality";
import { Button, Icon } from "../atoms";

interface Props {
  tracks: TrackItem[];
  notation: Settings["keyNotation"];
  onFilter: (f: Filter) => void;
  onCleanUp: () => void;
  /** Checks the audio of tracks analysed before the quality checks (or never). */
  onCheckAudio: (ids: string[]) => void;
}

/** A bar, column or key: its tracks' titles go in the tooltip. */
type Row = { label: string; count: number; names: string[] };

const titleOf = (t: TrackItem) => t.proposed.title.trim() || t.fileName;

/** Counts by label, biggest first; the rest after `top` folded into "Other". `items` are [label, track title]. */
function tally(items: [string, string][], top = 8, other = "Other"): Row[] {
  const m = new Map<string, string[]>();
  for (const [v, name] of items) m.set(v, [...(m.get(v) ?? []), name]);
  const rows = [...m.entries()].map(([label, names]) => ({ label, count: names.length, names })).sort((a, b) => b.count - a.count || a.label.localeCompare(b.label));
  if (rows.length <= top) return rows;
  const rest = rows.slice(top);
  return [...rows.slice(0, top), { label: other, count: rest.reduce((s, r) => s + r.count, 0), names: rest.flatMap((r) => r.names) }];
}

/** Tracks whose value falls in [lo, hi), as a column. */
const bin = (tracks: TrackItem[], label: string, inBin: (t: TrackItem) => boolean): Row => {
  const names = tracks.filter(inBin).map(titleOf);
  return { label, count: names.length, names };
};

/* ---- Tooltips: hover or focus a bar, column or key to see what is in it ---- */
type TipContent = { key: string; title: string; count: number; total?: number; names: string[] };
type Tip = TipContent & { x: number; y: number };
const TIP_NAMES = 3;

/** The hovered item of one chart, and the props that make an item report itself. */
function useTip() {
  const [tip, setTip] = useState<Tip | null>(null);
  const bind = (c: TipContent) => ({
    tabIndex: 0,
    onPointerEnter: (e: PointerEvent) => setTip({ ...c, x: e.clientX, y: e.clientY }),
    onPointerMove: (e: PointerEvent) => setTip({ ...c, x: e.clientX, y: e.clientY }),
    onPointerLeave: () => setTip(null),
    onFocus: (e: FocusEvent<Element>) => {
      const r = e.currentTarget.getBoundingClientRect();
      setTip({ ...c, x: r.left + r.width / 2, y: r.top });
    },
    onBlur: () => setTip(null),
  });
  return { tip, bind, hovering: tip ? " stats__chart--hover" : "", on: (key: string) => (tip?.key === key ? " stats__hit--on" : "") };
}

/** A small panel by the pointer, as Charts shows on the Mac: what the item is, how many tracks, which ones. */
function ChartTip({ tip }: { tip: Tip | null }) {
  if (!tip) return null;
  const flip = tip.x > window.innerWidth / 2;
  const shown = tip.names.slice(0, TIP_NAMES);
  return (
    <div className={flip ? "chart-tip chart-tip--flip" : "chart-tip"} role="tooltip" style={{ "--tip-x": `${tip.x}px`, "--tip-y": `${tip.y}px` } as CSSProperties}>
      <span className="chart-tip__title">{tip.title}</span>
      <span className="chart-tip__value">
        {plural(tip.count, "track")}
        {tip.total ? ` · ${pct(tip.count, tip.total)}%` : ""}
      </span>
      {shown.length > 0 && (
        <ul className="chart-tip__names">
          {shown.map((n, i) => (
            <li key={i}>{n}</li>
          ))}
          {tip.names.length > shown.length && <li className="chart-tip__more">and {tip.names.length - shown.length} more</li>}
        </ul>
      )}
    </div>
  );
}

const pct = (n: number, of: number) => (of ? Math.round((n / of) * 100) : 0);

function Card({ title, note, action, children }: { title: string; note?: string; action?: React.ReactNode; children: React.ReactNode }) {
  return (
    <section className="stats__card">
      <header className="stats__card-head">
        <div className="stats__card-titles">
          <h3 className="stats__title">{title}</h3>
          {note && <p className="stats__note">{note}</p>}
        </div>
        {action}
      </header>
      {children}
    </section>
  );
}

/** A titled run of cards, like a section in System Settings. */
function Section({ title, narrow, children }: { title: string; narrow?: boolean; children: React.ReactNode }) {
  return (
    <section className="stats__section">
      <h2 className="stats__section-title">{title}</h2>
      <div className={narrow ? "stats__cards stats__cards--narrow" : "stats__cards"}>{children}</div>
    </section>
  );
}

const plural = (n: number, one: string, many = `${one}s`) => `${n} ${n === 1 ? one : many}`;

/** Horizontal bars, as in Storage settings: the share, or the number of tracks. */
function Bars({ rows, total, empty, counts }: { rows: Row[]; total: number; empty: string; counts?: boolean }) {
  const { tip, bind, hovering, on } = useTip();
  if (!rows.length) return <p className="stats__empty">{empty}</p>;
  const max = Math.max(1, ...rows.map((r) => r.count));
  return (
    <>
    <ChartTip tip={tip} />
    <ul className={`stats__bars${hovering}`}>
      {rows.map((r) => (
        <li key={r.label} className={`stats__bar stats__hit${on(r.label)}`} style={{ "--share": `${counts ? (r.count / max) * 100 : pct(r.count, total)}%` } as CSSProperties} {...bind({ key: r.label, title: r.label, count: r.count, total: counts ? undefined : total, names: r.names })}>
          <span className="stats__bar-label">{r.label}</span>
          <span className="stats__bar-track" aria-hidden="true">
            <span className="stats__bar-fill" />
          </span>
          <span className="stats__bar-value">{counts ? r.count : `${pct(r.count, total)}%`}</span>
        </li>
      ))}
    </ul>
    </>
  );
}

/** Columns over a range, for BPM and energy. */
/** `name` turns a column's label into its tooltip heading: "120" → "120–129 BPM". */
function Histogram({ bins, label, total, name }: { bins: Row[]; label: string; total: number; name: (label: string) => string }) {
  const { tip, bind, hovering, on } = useTip();
  const max = Math.max(1, ...bins.map((b) => b.count));
  return (
    <div className={`stats__histogram${hovering}`} role="group" aria-label={label}>
      <ChartTip tip={tip} />
      {bins.map((b) => (
        <div
          key={b.label}
          className={`stats__column stats__hit${on(b.label)}`}
          aria-label={`${name(b.label)}: ${plural(b.count, "track")}`}
          style={{ "--share": `${(b.count / max) * 100}%` } as CSSProperties}
          {...bind({ key: b.label, title: name(b.label), count: b.count, total, names: b.names })}
        >
          <span className="stats__column-fill" />
          <span className="stats__column-label">{b.label}</span>
        </div>
      ))}
    </div>
  );
}

/** The Camelot wheel: minor keys inside, major outside, shaded by how many tracks are in each. */
function KeyWheel({ keys, keyed, notation }: { keys: Map<string, string[]>; keyed: number; notation: Settings["keyNotation"] }) {
  const { tip, bind, hovering, on } = useTip();
  const max = Math.max(1, ...[...keys.values()].map((n) => n.length));
  const seg = (n: number, inner: number, outer: number) => {
    const a0 = ((n - 1) / 12) * Math.PI * 2 - Math.PI / 2 - Math.PI / 12;
    const a1 = a0 + (Math.PI * 2) / 12;
    const p = (r: number, a: number) => `${50 + r * Math.cos(a)} ${50 + r * Math.sin(a)}`;
    return `M${p(inner, a0)} L${p(outer, a0)} A${outer} ${outer} 0 0 1 ${p(outer, a1)} L${p(inner, a1)} A${inner} ${inner} 0 0 0 ${p(inner, a0)} Z`;
  };
  const labelAt = (n: number, r: number) => {
    const a = ((n - 1) / 12) * Math.PI * 2 - Math.PI / 2;
    return { x: 50 + r * Math.cos(a), y: 50 + r * Math.sin(a) };
  };
  return (
    <>
    <ChartTip tip={tip} />
    <svg className={`stats__wheel${hovering}`} viewBox="0 0 100 100" role="group" aria-label="Keys on the Camelot wheel">
      {CAMELOT.map((k) => {
        const n = parseInt(k, 10);
        const minor = k.endsWith("A");
        const names = keys.get(k) ?? [];
        const c = names.length;
        // Both names in the heading: "8A · A minor", whichever notation the list uses.
        const title = `${k} · ${keyLabel(k, "musical")}`;
        const [inner, outer] = minor ? [22, 35] : [36, 49];
        const at = labelAt(n, (inner + outer) / 2);
        return (
          <g key={k}>
            <path
              d={seg(n, inner, outer)}
              className={`stats__wheel-seg stats__hit${on(k)}`}
              aria-label={`${title}: ${plural(c, "track")}`}
              style={{ "--key-chip": `var(--key-${n})`, "--share": c / max } as CSSProperties}
              {...bind({ key: k, title, count: c, total: keyed, names })}
            />
            <text x={at.x} y={at.y} className={c / max > 0.5 ? "stats__wheel-label stats__wheel-label--on" : "stats__wheel-label"}>
              {keyLabel(k, notation)}
            </text>
          </g>
        );
      })}
    </svg>
    </>
  );
}

export function Stats({ tracks, notation, onFilter, onCleanUp, onCheckAudio }: Props) {
  const s = useMemo(() => {
    const total = tracks.length;
    const by = (f: (t: TrackItem) => string) => tracks.map((t): [string, string] => [f(t), titleOf(t)]);
    const genres = tally(by((t) => t.proposed.genre.trim() || "No genre"));
    const bpmBins: Row[] = [];
    for (let b = 70; b < 180; b += 10) bpmBins.push(bin(tracks, `${b}`, (t) => (t.proposed.bpm ?? 0) >= b && (t.proposed.bpm ?? 0) < b + 10));
    const energyBins: Row[] = Array.from({ length: 10 }, (_, i) => bin(tracks, `${i + 1}`, (t) => t.analysis?.energy === i + 1));
    const keys = new Map<string, string[]>();
    for (const t of tracks) if (t.proposed.key) keys.set(t.proposed.key, [...(keys.get(t.proposed.key) ?? []), titleOf(t)]);
    const keyed = [...keys.values()].reduce((a, b) => a + b.length, 0);
    const minor = [...keys.entries()].filter(([k]) => k.endsWith("A")).reduce((a, [, n]) => a + n.length, 0);
    const formats = tally(by((t) => (t.info.format || t.fileName.split(".").pop() || "?").toUpperCase()));
    const rates = tally(by((t) => (t.info.sampleRate ? `${Math.round(t.info.sampleRate / 100) / 10} kHz` : "Unknown")));
    const eras = tally(
      by((t) => (t.proposed.year ? `${Math.floor(t.proposed.year / 10) * 10}s` : "No year")),
      8,
    ).sort((a, b) => a.label.localeCompare(b.label));
    const lufs = tracks.map((t) => t.analysis?.lufs).filter((v): v is number => v != null);
    const mid = median(lufs);
    const far = mid == null ? 0 : lufs.filter((l) => Math.abs(l - mid) > 3).length;
    const issues = tally(tracks.flatMap((t) => qualityIssues(t).map((i): [string, string] => [ISSUE_NAMES[i.kind] ?? i.kind, titleOf(t)])), 9);
    const unchecked = tracks.filter((t) => !qualityChecked(t)).map((t) => t.id);
    const health = libraryHealth(tracks, (t) => qualityIssues(t).length);
    const lufsBins: Row[] = [];
    for (let l = -24; l < -4; l += 2) lufsBins.push(bin(tracks, `${l}`, (t) => t.analysis?.lufs != null && t.analysis.lufs >= l && t.analysis.lufs < l + 2));
    const flagged = tracks.filter((t) => qualityIssues(t).length > 0).length;
    const seconds = tracks.reduce((a, t) => a + (t.info.duration || 0), 0);
    const bpm = median(tracks.map((t) => t.proposed.bpm).filter((v): v is number => !!v));
    return { total, genres, bpmBins, energyBins, keys, keyed, minor, formats, rates, eras, lufs, lufsBins, mid, far, issues, flagged, unchecked, health, seconds, bpm };
  }, [tracks]);

  const grade = s.health.score >= 85 ? "good" : s.health.score >= 60 ? "fair" : "poor";
  const gradeText = { good: "In good shape", fair: "Could use some work", poor: "Needs work" }[grade];
  return (
    <div className="stats">
      <div className="stats__page">
        <dl className="stats__summary">
          <div>
            <dt>Tracks</dt>
            <dd>{s.total}</dd>
          </div>
          <div>
            <dt>Playing Time</dt>
            <dd>{duration(s.seconds)}</dd>
          </div>
          <div>
            <dt>Median BPM</dt>
            <dd>{s.bpm != null ? Math.round(s.bpm) : "–"}</dd>
          </div>
          <div>
            <dt>Median Loudness</dt>
            <dd>
              {s.mid != null ? s.mid.toFixed(1) : "–"}
              {s.mid != null && <small> LUFS</small>}
            </dd>
          </div>
        </dl>

        <section className="stats__section">
          <h2 className="stats__section-title">Library Health</h2>
          <div className="stats__group">
            <div className="stats__row stats__row--head">
              <div className={`stats__score stats__score--${grade}`} role="img" aria-label={`Health ${s.health.score} out of 100`}>
                <svg className="stats__score-ring" viewBox="0 0 36 36" aria-hidden>
                  <circle className="stats__score-track" cx="18" cy="18" r="16" />
                  {s.health.score > 0 && <circle className="stats__score-fill" cx="18" cy="18" r="16" pathLength={100} strokeDasharray={`${s.health.score} 100`} />}
                </svg>
                <span>{s.health.score}</span>
              </div>
              <div className="stats__row-text">
                <span className="stats__row-title">{gradeText}</span>
                <span className="stats__note">How complete the details are and how the audio holds up, out of 100.</span>
              </div>
              <div className="stats__actions">
                {s.unchecked.length > 0 && <Button onClick={() => onCheckAudio(s.unchecked)}>Check Audio…</Button>}
                <Button onClick={onCleanUp}>Clean Up Names…</Button>
              </div>
            </div>
            {s.health.checks.map((c) => (
              <div key={c.label} className="stats__row">
                <span className={c.missing ? "stats__state stats__state--warn" : "stats__state"}>
                  <Icon name={c.missing ? "alert" : "check"} />
                </span>
                <span className="stats__row-label">{c.label}</span>
                <span className={c.missing ? "stats__value stats__value--warn" : "stats__value"}>{c.missing ? `${c.missing} ${c.noun ?? "missing"}` : "All set"}</span>
                <span className="stats__row-action">
                  {c.missing > 0 && c.filter && (
                    <Button variant="link" onClick={() => onFilter({ kind: c.filter! })}>
                      Show
                    </Button>
                  )}
                </span>
              </div>
            ))}
          </div>
        </section>

        <Section title="Music">
          <Card title="Genres">
            <Bars rows={s.genres} total={s.total} empty="No tracks yet." />
          </Card>
          <Card title="Keys" note={s.keyed ? `${pct(s.minor, s.keyed)}% minor, ${pct(s.keyed - s.minor, s.keyed)}% major` : "No keys yet: analyze the tracks first."}>
            <KeyWheel keys={s.keys} keyed={s.keyed} notation={notation} />
          </Card>
          <Card title="BPM" note="Tracks in steps of 10 BPM.">
            <Histogram bins={s.bpmBins} total={s.total} label="Tracks by BPM, in steps of 10" name={(l) => `${l}–${Number(l) + 9} BPM`} />
          </Card>
          <Card title="Energy" note="From the audio: loudness, brightness and drive.">
            <Histogram bins={s.energyBins} total={s.total} label="Tracks by energy, 1 to 10" name={(l) => `Energy ${l} of 10`} />
          </Card>
          <Card title="Loudness" note={s.mid == null ? "Analyze or check the audio to measure loudness." : s.far ? `${plural(s.far, "track")} more than 3 dB from the rest: watch the gain.` : "All within 3 dB of each other."}>
            {s.mid != null && <Histogram bins={s.lufsBins} total={s.total} label="Tracks by loudness, in steps of 2 LUFS" name={(l) => `${l} to ${Number(l) + 2} LUFS`} />}
          </Card>
          <Card
            title="Quality"
            note={s.issues.length ? `${plural(s.flagged, "track")} with a problem.` : s.unchecked.length ? `${plural(s.unchecked.length, "track")} not checked yet.` : "No problems found."}
            action={
              s.issues.length > 0 ? (
                <Button variant="link" onClick={() => onFilter({ kind: "quality" })}>
                  Show
                </Button>
              ) : (
                s.unchecked.length > 0 && <Button onClick={() => onCheckAudio(s.unchecked)}>Check Audio…</Button>
              )
            }
          >
            {s.issues.length > 0 && <Bars rows={s.issues} total={s.total} empty="" counts />}
          </Card>
        </Section>

        <Section title="Files" narrow>
          <Card title="Formats">
            <Bars rows={s.formats} total={s.total} empty="No tracks yet." />
          </Card>
          <Card title="Sample Rates">
            <Bars rows={s.rates} total={s.total} empty="No tracks yet." />
          </Card>
          <Card title="Eras">
            <Bars rows={s.eras} total={s.total} empty="No years yet." />
          </Card>
        </Section>
      </div>
    </div>
  );
}

/** "1 hr 12 min", "38 min". */
function duration(sec: number) {
  const m = Math.round(sec / 60);
  return m >= 60 ? `${Math.floor(m / 60)} hr ${m % 60} min` : `${m} min`;
}

export const ISSUE_NAMES: Record<string, string> = {
  fakeLossless: "Not really lossless",
  lowSource: "Low-bitrate source",
  lowBitrate: "Low bitrate",
  clipping: "Clipping",
  mono: "Mono",
  silentChannel: "Silent channel",
  leadingSilence: "Silence at the start",
  trailingSilence: "Silence at the end",
  highRate: "Sample rate too high",
  heAac: "HE-AAC (players play its core only)",
};
