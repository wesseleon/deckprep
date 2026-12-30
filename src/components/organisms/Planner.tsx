import { useEffect, useMemo, useState, type CSSProperties } from "react";
import { api, formatDuration, keyLabel, type Chapter, type ChapterKind, type DjSet, type Gig, type Handover, type LibraryView, type MixStyle, type Planner, type Settings, type SmartCrate, type TrackItem } from "../../api";
import { popupMenu, type MenuEntry } from "../../contextMenu";
import { player } from "../../player";
import { Button, Icon, Popup, Switch, TextField, type Option } from "../atoms";
import { CoverArt, PrefGroup, PrefRow } from "../molecules";
import { MixTutor, STYLE_NAME } from "./MixTutor";
import { keyChipStyle } from "./TrackTable";

type Notation = Settings["keyNotation"];

// ---------- Chapters ----------

/** Each kind of chapter and the energy it moves through, start to end (1–10), as the planner plans it. */
export const CHAPTERS: { kind: ChapterKind; name: string; energy: [number, number]; about: string }[] = [
  { kind: "warmUp", name: "Warm-Up", energy: [2.5, 4.5], about: "Low energy, slower tempos, room to talk." },
  { kind: "opening", name: "Opening", energy: [4, 5.5], about: "The floor fills: steady grooves." },
  { kind: "build", name: "Build", energy: [5, 7.5], about: "Energy and tempo climb towards the peak." },
  { kind: "peak", name: "Peak Time", energy: [7.5, 9.5], about: "The fastest, hardest tracks of the night." },
  { kind: "afterPeak", name: "After the Peak", energy: [8, 6], about: "Easing off, still moving." },
  { kind: "closing", name: "Closing", energy: [6, 4], about: "Bringing the night home." },
  { kind: "sunrise", name: "Sunrise", energy: [4, 2.5], about: "Slow and warm, for the last ones standing." },
  { kind: "backToBack", name: "Back to Back", energy: [5.5, 7], about: "Trading tracks with another DJ: the middle ground." },
];
const chapterOf = (k: ChapterKind) => CHAPTERS.find((c) => c.kind === k)!;

const LENGTHS = [15, 30, 45, 60, 75, 90, 120, 150, 180, 240];
/** A night is at most 8 hours. */
export const MAX_NIGHT = 480;
/** Seconds of a track heard on its own when its mix points aren't known: the planner's estimate. */
const OVERLAP = 60;

/** "45 min", "1 h", "2 h 05 min". */
export function hm(minutes: number) {
  const m = Math.round(minutes);
  const h = Math.floor(m / 60);
  return h ? `${h} h${m % 60 ? ` ${String(m % 60).padStart(2, "0")} min` : ""}` : `${m} min`;
}

/** The clock time `secs` after "23:00". */
export function clockAt(start: string, secs: number) {
  const [h, m] = start.split(":").map(Number);
  if (Number.isNaN(h) || Number.isNaN(m)) return "";
  const t = Math.round(h * 60 + m + secs / 60);
  return `${String(Math.floor(t / 60) % 24).padStart(2, "0")}:${String(t % 60).padStart(2, "0")}`;
}

export const newId = () => Math.random().toString(36).slice(2, 10);

export function newSet(name: string): DjSet {
  return { id: newId(), name, chapters: [{ kind: "warmUp", minutes: 60, trackIds: [] }, { kind: "build", minutes: 60, trackIds: [] }, { kind: "peak", minutes: 60, trackIds: [] }], styles: [] };
}

export function newGig(name: string): Gig {
  const d = new Date();
  return { id: newId(), name, venue: "", date: d.toISOString().slice(0, 10), start: "23:00", slotMinutes: 120, setIds: [] };
}

export function newCrate(name: string): SmartCrate {
  return { id: newId(), name, genres: [], bpmMin: 0, bpmMax: 0, energyMin: 0, energyMax: 0, keys: [], keyNeighbours: false, yearMin: 0, yearMax: 0, addedDays: 0, favourites: false };
}

export const setTrackIds = (s: DjSet) => s.chapters.flatMap((c) => c.trackIds);

/** A gig's sets in the order they play: the order the planner lists them. */
export const gigSets = (g: Gig, p: Planner) => p.sets.filter((s) => g.setIds.includes(s.id));
export const gigTrackIds = (g: Gig, p: Planner) => gigSets(g, p).flatMap(setTrackIds);

// ---------- Timing ----------

/** Mix points for every handover of a list, by "fromId>toId". Null while they're worked out. */
export function useHandovers(ids: string[], styles: [string, MixStyle][], doubleDrop: boolean) {
  const [map, setMap] = useState<Map<string, Handover> | null>(null);
  const key = JSON.stringify([ids, styles, doubleDrop]);
  useEffect(() => {
    let live = true;
    if (ids.length < 2) {
      setMap(new Map());
      return;
    }
    api.mixPoints(ids, styles, doubleDrop).then(
      (hs) => live && setMap(new Map(hs.map((h) => [`${h.from}>${h.to}`, h]))),
      () => live && setMap(new Map()),
    );
    return () => {
      live = false;
    };
  }, [key]);
  return map;
}

/** When each track starts in the set (seconds), where it's played from, and the set's length,
 *  from the real mix points where they're known. */
export function timing(ids: string[], byId: Map<string, TrackItem>, hand: Map<string, Handover> | null) {
  const starts: number[] = [];
  const entries: number[] = [];
  ids.forEach((id, i) => {
    if (i === 0) {
      starts.push(0);
      entries.push(0);
      return;
    }
    const prev = byId.get(ids[i - 1]);
    const h = hand?.get(`${ids[i - 1]}>${id}`);
    const dur = prev?.info.duration ?? 0;
    const heard = h ? h.transition.aStart - entries[i - 1] : dur - entries[i - 1] - OVERLAP;
    starts.push(starts[i - 1] + Math.max(30, heard));
    entries.push(h ? h.transition.bStart : 0);
  });
  const last = ids.length - 1;
  const total = last < 0 ? 0 : starts[last] + Math.max(0, (byId.get(ids[last])?.info.duration ?? 0) - entries[last]);
  return { starts, entries, total };
}

const energyOf = (t?: TrackItem) => t?.analysis?.energy ?? 0;

// ---------- Set ----------

interface SetProps {
  set: DjSet;
  library: LibraryView;
  notation: Notation;
  /** Clock time the set starts at, from its gig. */
  start?: string;
  selected: Set<string>;
  onSelect: (ids: Set<string>) => void;
  onChange: (s: DjSet) => void;
  onMakeCrate: (s: DjSet) => void;
  onExport: (name: string, ids: string[], from?: Element) => void;
}

export function SetView({ set, library, notation, start, selected, onSelect, onChange, onMakeCrate, onExport }: SetProps) {
  const byId = useMemo(() => new Map(library.tracks.map((t) => [t.id, t])), [library.tracks]);
  const ids = setTrackIds(set);
  const [doubleDrop, setDoubleDrop] = useState(true);
  const hand = useHandovers(ids, set.styles, doubleDrop);
  const time = timing(ids, byId, hand);
  const [chapterIdx, setChapterIdx] = useState(0);
  const [open, setOpen] = useState<string | null>(null);
  const [planning, setPlanning] = useState(false);
  const night = set.chapters.reduce((n, c) => n + c.minutes, 0);
  const ch = set.chapters[Math.min(chapterIdx, set.chapters.length - 1)];

  const update = (chapters: Chapter[]) => onChange({ ...set, chapters });
  const plan = async () => {
    setPlanning(true);
    try {
      update(await api.planChapters(set.chapters));
    } finally {
      setPlanning(false);
    }
  };
  const addChapter = (e: { currentTarget: Element }) =>
    popupMenu(
      CHAPTERS.map((c) => ({
        text: c.name,
        enabled: night + 60 <= MAX_NIGHT,
        action: () => {
          update([...set.chapters, { kind: c.kind, minutes: Math.min(60, MAX_NIGHT - night), trackIds: [] }]);
          setChapterIdx(set.chapters.length);
        },
      })),
      e.currentTarget,
    ).catch(() => {});
  const setChapter = (i: number, c: Partial<Chapter>) => update(set.chapters.map((x, j) => (j === i ? { ...x, ...c } : x)));
  const moveTrack = (id: string, d: number) => {
    const at = ids.indexOf(id);
    const to = at + d;
    if (at < 0 || to < 0 || to >= ids.length) return;
    // Moves within the flat order; each chapter keeps its share of tracks.
    const order = [...ids];
    [order[at], order[to]] = [order[to], order[at]];
    let k = 0;
    update(set.chapters.map((c) => ({ ...c, trackIds: c.trackIds.map(() => order[k++]) })));
  };
  const removeTrack = (id: string) => update(set.chapters.map((c) => ({ ...c, trackIds: c.trackIds.filter((x) => x !== id) })));
  const trackMenu = (t: TrackItem) => {
    const i = ids.indexOf(t.id);
    const entries: MenuEntry[] = [
      { text: "Play", action: () => player.play(t) },
      "-",
      { text: "Move Up", enabled: i > 0, action: () => moveTrack(t.id, -1) },
      { text: "Move Down", enabled: i < ids.length - 1, action: () => moveTrack(t.id, 1) },
      "-",
      { text: "Remove from Set", action: () => removeTrack(t.id) },
    ];
    popupMenu(entries).catch(() => {});
  };
  const setStyle = (key: string, s: MixStyle) => onChange({ ...set, styles: [...set.styles.filter(([k]) => k !== key), [key, s]] });

  // The energy line: planned per chapter, and the tracks as they are.
  const chart = useMemo(() => {
    const W = 1000, H = 100;
    const total = Math.max(1, night * 60);
    const y = (e: number) => H - ((e - 1) / 9) * (H - 8) - 4;
    let at = 0;
    const plan: string[] = [];
    const bounds: number[] = [];
    for (const c of set.chapters) {
      const [e0, e1] = chapterOf(c.kind).energy;
      const x0 = (at / total) * W, x1 = ((at + c.minutes * 60) / total) * W;
      plan.push(`M${x0.toFixed(1)} ${y(e0).toFixed(1)}L${x1.toFixed(1)} ${y(e1).toFixed(1)}`);
      at += c.minutes * 60;
      bounds.push(x1);
    }
    // One stepped line through the tracks' energy, broken only where a track has none.
    let steps = "";
    let drawing = false;
    ids.forEach((id, i) => {
      const e = energyOf(byId.get(id));
      if (!e) return void (drawing = false);
      const x0 = (Math.min(time.starts[i], total) / total) * W;
      const x1 = (Math.min(time.starts[i + 1] ?? time.total, total) / total) * W;
      steps += `${drawing ? "V" : `M${x0.toFixed(1)} `}${y(e).toFixed(1)}H${x1.toFixed(1)}`;
      drawing = true;
    });
    return { W, H, plan: plan.join(" "), steps, bounds: bounds.slice(0, -1) };
  }, [set.chapters, ids.join("|"), time.total, night]);

  let n = 0;
  const empty = ids.length === 0;
  return (
    <div className="planner">
      <div className="planner__page">
        <header className="planner__header">
          <div className="planner__titles">
            <input className="planner__title" value={set.name} aria-label="Set name" onChange={(e) => onChange({ ...set, name: e.target.value })} spellCheck={false} />
            <p className="planner__subtitle">
              {empty ? `${set.chapters.length} chapters · ${hm(night)} planned` : `${ids.length} tracks · plays ${hm(time.total / 60)} of ${hm(night)}`}
              {start && ` · from ${start} to ${clockAt(start, empty ? night * 60 : time.total)}`}
            </p>
          </div>
          <div className="planner__actions">
            <Button onClick={plan} disabled={planning} title="Fill the chapters with tracks from this library by energy, tempo and key. Tracks already in the set stay.">
              {planning ? "Planning…" : empty ? "Plan Tracks" : "Fill Gaps"}
            </Button>
            <Button icon="play" disabled={empty} onClick={() => player.playSet(ids.map((id) => byId.get(id)).filter((t): t is TrackItem => !!t))}>
              Play Set
            </Button>
            <Button
              icon="share"
              disabled={empty}
              onClick={(e) =>
                popupMenu([
                  { text: "Make Crate on the Stick", action: () => onMakeCrate(set) },
                  "-",
                  { text: "Export for Another DJ App…", action: () => onExport(set.name, ids) },
                ], e.currentTarget).catch(() => {})
              }
              aria-label="Make a crate"
              title="Make a crate of this set"
            />
          </div>
        </header>

        <section className="planner__card" aria-label="Chapters">
          <div className="planner__strip" role="tablist" aria-label="Chapters">
            {set.chapters.map((c, i) => (
              <button
                key={i}
                type="button"
                role="tab"
                aria-selected={i === chapterIdx}
                className={i === chapterIdx ? "planner__segment planner__segment--on" : "planner__segment"}
                style={{ flexGrow: c.minutes } as CSSProperties}
                onClick={() => setChapterIdx(i)}
              >
                <span className="planner__segment-name">{chapterOf(c.kind).name}</span>
                <span className="planner__segment-length">{hm(c.minutes)}</span>
              </button>
            ))}
            <Button variant="plain" icon="plus" onClick={addChapter} disabled={night >= MAX_NIGHT} aria-label="Add Chapter" title={night >= MAX_NIGHT ? "A night is at most 8 hours." : "Add Chapter"} />
          </div>
          <svg className="planner__chart" viewBox={`0 0 ${chart.W} ${chart.H}`} preserveAspectRatio="none" role="img" aria-label="Energy across the set: planned, and the tracks as they are">
            {chart.bounds.map((x) => (
              <line key={x} className="planner__chart-bound" x1={x} x2={x} y1={0} y2={chart.H} vectorEffect="non-scaling-stroke" />
            ))}
            <path className="planner__chart-plan" d={chart.plan} vectorEffect="non-scaling-stroke" />
            <path className="planner__chart-line" d={chart.steps} vectorEffect="non-scaling-stroke" />
          </svg>
          <div className="planner__legend" aria-hidden>
            <span className="planner__legend-plan">Planned energy</span>
            <span className="planner__legend-line">Tracks</span>
          </div>
          {ch && (
            <div className="planner__chapter">
              <Popup
                className="popup--leading"
                label="Kind of chapter"
                value={ch.kind}
                options={CHAPTERS.map((c): Option<ChapterKind> => ({ value: c.kind, label: c.name }))}
                onChange={(kind) => setChapter(chapterIdx, { kind })}
              />
              <Popup
                className="popup--leading"
                label="Length"
                value={String(ch.minutes)}
                options={[...new Set([...LENGTHS, ch.minutes])].sort((a, b) => a - b).map((m) => ({ value: String(m), label: hm(m), disabled: night - ch.minutes + m > MAX_NIGHT }))}
                onChange={(m) => setChapter(chapterIdx, { minutes: Number(m) })}
              />
              <span className="planner__chapter-about">{chapterOf(ch.kind).about}</span>
              <Button
                variant="plain"
                icon="trash"
                disabled={set.chapters.length < 2}
                aria-label="Remove Chapter"
                title="Remove Chapter"
                onClick={() => {
                  update(set.chapters.filter((_, j) => j !== chapterIdx));
                  setChapterIdx(Math.max(0, chapterIdx - 1));
                }}
              />
            </div>
          )}
        </section>

        {empty ? (
          <div className="planner__empty">
            <Icon name="set" />
            <p>Choose the chapters of your night, then Plan Tracks picks them from this library by energy, tempo and key, to the minute.</p>
            {!library.tracks.some((t) => t.analysis) && <p className="planner__empty-note">Analyze the tracks first: their tempo, key and energy guide the plan.</p>}
          </div>
        ) : (
          set.chapters.map((c, ci) => {
            const first = n;
            n += c.trackIds.length;
            const from = time.starts[first] ?? 0;
            const to = c.trackIds.length ? (time.starts[n] ?? time.total) : from;
            return (
              <section key={ci} className="planner__card planner__card--list" aria-label={chapterOf(c.kind).name}>
                <header className="planner__group">
                  <h2>{chapterOf(c.kind).name}</h2>
                  <span>
                    {c.trackIds.length ? `${start ? `${clockAt(start, from)}–${clockAt(start, to)} · ` : ""}${hm((to - from) / 60)} of ${hm(c.minutes)}` : `Empty · ${hm(c.minutes)}`}
                  </span>
                </header>
                {c.trackIds.length > 0 && (
                  <div className="planner__track planner__track--head" aria-hidden>
                    <span />
                    <span>Title</span>
                    <span className="planner__num">BPM</span>
                    <span className="planner__key">Key</span>
                    <span className="planner__num">Energy</span>
                    <span className="planner__num">{start ? "Starts" : "At"}</span>
                  </div>
                )}
                <ol className="planner__tracks">
                  {c.trackIds.map((id, k) => {
                    const i = first + k;
                    const t = byId.get(id);
                    const next = ids[i + 1];
                    const key = next ? `${id}>${next}` : "";
                    const h = key ? hand?.get(key) : undefined;
                    const nt = next ? byId.get(next) : undefined;
                    if (!t) return null;
                    return (
                      <li key={id}>
                        <button
                          type="button"
                          className={selected.has(id) ? "planner__track planner__track--on" : "planner__track"}
                          onClick={() => onSelect(new Set([id]))}
                          onDoubleClick={() => player.play(t)}
                          onContextMenu={(e) => {
                            e.preventDefault();
                            trackMenu(t);
                          }}
                        >
                          <span className="planner__index">{i + 1}</span>
                          <CoverArt art={t.proposedArt ?? t.currentArt} size="thumb" />
                          <span className="planner__name">
                            <span className="planner__track-title">{t.proposed.title || t.fileName}</span>
                            <span className="planner__track-artist">{t.proposed.artist}</span>
                          </span>
                          <span className="planner__num">{Math.round(t.proposed.bpm ?? t.analysis?.bpm ?? 0) || ""}</span>
                          <span className="planner__key">{t.proposed.key && <span className="key-chip" style={keyChipStyle(t.proposed.key)}>{keyLabel(t.proposed.key, notation)}</span>}</span>
                          <span className="planner__num" title="Energy">{energyOf(t) || ""}</span>
                          <span className="planner__num planner__time">{start ? clockAt(start, time.starts[i]) : formatDuration(time.starts[i])}</span>
                        </button>
                        {next && nt && (
                          <>
                            <button type="button" className={open === key ? "planner__handover planner__handover--open" : "planner__handover"} aria-expanded={open === key} onClick={() => setOpen(open === key ? null : key)} disabled={!h} title={h ? "Show how to mix these two" : "Analyze both tracks to get mix points"}>
                              <span className={open === key ? "planner__disclosure planner__disclosure--open" : "planner__disclosure"} aria-hidden>
                                <Icon name="chevron" small />
                              </span>
                              <Icon name="mix" small />
                              {h ? (
                                <span>
                                  {STYLE_NAME[h.transition.style]} · B in at {formatDuration(h.transition.aStart)} · {Math.abs(h.transition.pitch) < 0.05 ? "same tempo" : `${h.transition.pitch > 0 ? "+" : "−"}${Math.abs(h.transition.pitch).toFixed(1)}%`}
                                  {h.transition.keyMatch === 0 && " · keys clash"}
                                </span>
                              ) : (
                                <span>{hand ? "No mix points: analyze both tracks" : "Working out the mix…"}</span>
                              )}
                            </button>
                            {open === key && h && <MixTutor a={t} b={nt} handover={h} onStyle={(s) => setStyle(key, s)} doubleDrop={doubleDrop} onDoubleDrop={setDoubleDrop} />}
                          </>
                        )}
                      </li>
                    );
                  })}
                </ol>
              </section>
            );
          })
        )}
      </div>
    </div>
  );
}

// ---------- Gig ----------

/** A set's length as it plays, from its mix points; reported up to the gig. */
function SetLength({ set, byId, onLength }: { set: DjSet; byId: Map<string, TrackItem>; onLength: (id: string, secs: number) => void }) {
  const ids = setTrackIds(set);
  const hand = useHandovers(ids, set.styles, true);
  const total = ids.length ? timing(ids, byId, hand).total : set.chapters.reduce((n, c) => n + c.minutes, 0) * 60;
  useEffect(() => onLength(set.id, total), [set.id, total]);
  return null;
}

interface GigProps {
  gig: Gig;
  planner: Planner;
  library: LibraryView;
  onChange: (g: Gig) => void;
  onOpenSet: (id: string) => void;
  onNewSet: () => void;
  onMakeCrate: (g: Gig) => void;
  onExport: (name: string, ids: string[], from?: Element) => void;
}

/** Slots off by at most this much count as filled. */
const SLOT_SLACK = 5;

export function GigView({ gig, planner, library, onChange, onOpenSet, onNewSet, onMakeCrate, onExport }: GigProps) {
  const byId = useMemo(() => new Map(library.tracks.map((t) => [t.id, t])), [library.tracks]);
  const [lengths, setLengths] = useState<Record<string, number>>({});
  const onLength = (id: string, secs: number) => setLengths((l) => (l[id] === secs ? l : { ...l, [id]: secs }));
  const sets = gigSets(gig, planner);
  const minutes = sets.reduce((n, s) => n + (lengths[s.id] ?? 0), 0) / 60;
  const off = minutes - gig.slotMinutes;
  const ids = sets.flatMap(setTrackIds);
  const date = gig.date ? new Date(`${gig.date}T12:00`) : null;
  const day = date && !Number.isNaN(date.getTime()) ? date.toLocaleDateString(undefined, { weekday: "long", day: "numeric", month: "long", year: "numeric" }) : "";
  const fit =
    sets.length === 0
      ? { tone: "info", text: "Add the sets you’ll play to see whether they fill the slot." }
      : Math.abs(off) <= SLOT_SLACK
        ? { tone: "good", text: `The sets play ${hm(minutes)}: they fill the ${hm(gig.slotMinutes)} slot.` }
        : off > 0
          ? { tone: "warn", text: `The sets play ${hm(minutes)}: ${hm(off)} longer than the ${hm(gig.slotMinutes)} slot.` }
          : { tone: "warn", text: `The sets play ${hm(minutes)}: ${hm(-off)} short of the ${hm(gig.slotMinutes)} slot.` };
  const slots = [...new Set([30, 45, 60, 90, 120, 150, 180, 240, 300, 360, 420, 480, gig.slotMinutes])].sort((a, b) => a - b);
  let at = 0;
  return (
    <div className="planner">
      {sets.map((s) => (
        <SetLength key={s.id} set={s} byId={byId} onLength={onLength} />
      ))}
      <div className="planner__page">
        <header className="planner__header">
          <div className="planner__titles">
            <input className="planner__title" value={gig.name} aria-label="Gig name" onChange={(e) => onChange({ ...gig, name: e.target.value })} spellCheck={false} />
            <p className="planner__subtitle">{[day, gig.venue, gig.start && `${gig.start}–${clockAt(gig.start, gig.slotMinutes * 60)}`].filter(Boolean).join(" · ")}</p>
          </div>
          <div className="planner__actions">
            <Button variant="primary" disabled={!ids.length} onClick={() => onMakeCrate(gig)} title="A playlist of every track of this gig, in order, written to the stick with Apply">
              Make Gig Crate
            </Button>
            <Button icon="share" disabled={!ids.length} onClick={(e) => onExport(gig.name, ids, e.currentTarget)} aria-label="Export for another DJ app" title="Export for Another DJ App…" />
          </div>
        </header>

        <div className={`planner__fit planner__fit--${fit.tone}`} role="status">
          <Icon name={fit.tone === "good" ? "check" : fit.tone === "warn" ? "alert" : "info"} />
          <span>{fit.text}</span>
        </div>

        <PrefGroup title="Details">
          <PrefRow title="Venue">
            <TextField className="planner__field" value={gig.venue} placeholder="Where" onChange={(e) => onChange({ ...gig, venue: e.target.value })} />
          </PrefRow>
          <PrefRow title="Date">
            <input type="date" className="text-field planner__field planner__field--date" value={gig.date} onChange={(e) => onChange({ ...gig, date: e.target.value })} />
          </PrefRow>
          <PrefRow title="Starts At">
            <input type="time" className="text-field planner__field planner__field--time" value={gig.start} onChange={(e) => onChange({ ...gig, start: e.target.value })} />
          </PrefRow>
          <PrefRow title="Slot Length">
            <Popup label="Slot length" value={String(gig.slotMinutes)} options={slots.map((m) => ({ value: String(m), label: hm(m) }))} onChange={(m) => onChange({ ...gig, slotMinutes: Number(m) })} />
          </PrefRow>
        </PrefGroup>

        <PrefGroup title="Sets" footer={planner.sets.length ? "Played in this order. Switch on the sets you’ll play at this gig." : undefined}>
          {planner.sets.map((s) => {
            const on = gig.setIds.includes(s.id);
            const from = at;
            if (on) at += lengths[s.id] ?? 0;
            return (
              <PrefRow
                key={s.id}
                title={s.name}
                description={on ? `${gig.start ? `${clockAt(gig.start, from)}–${clockAt(gig.start, at)} · ` : ""}${hm((lengths[s.id] ?? 0) / 60)} · ${setTrackIds(s).length} tracks` : `${setTrackIds(s).length} tracks`}
              >
                <Button variant="plain" onClick={() => onOpenSet(s.id)}>
                  Open
                </Button>
                <Switch label={`Play ${s.name} at this gig`} checked={on} onChange={(v) => onChange({ ...gig, setIds: v ? [...gig.setIds, s.id] : gig.setIds.filter((x) => x !== s.id) })} />
              </PrefRow>
            );
          })}
          {planner.sets.length === 0 && (
            <PrefRow title="No sets yet" description="Plan a set, then add it here.">
              <Button onClick={onNewSet}>New Set</Button>
            </PrefRow>
          )}
        </PrefGroup>
      </div>
    </div>
  );
}

// ---------- Smart crate ----------

const ADDED: Option<string>[] = [
  { value: "0", label: "Any Time" },
  { value: "7", label: "In the Last Week" },
  { value: "30", label: "In the Last Month" },
  { value: "90", label: "In the Last 3 Months" },
  { value: "365", label: "In the Last Year" },
];
const KEYS = Array.from({ length: 12 }, (_, i) => [`${i + 1}A`, `${i + 1}B`]).flat();
const ANY = "";

/** The rules of a smart crate, above the tracks that match them, as Finder shows a smart folder's. */
export function CrateRules({ crate, library, notation, count, onChange, onMakeCrate, onExport }: { crate: SmartCrate; library: LibraryView; notation: Notation; count: number; onChange: (c: SmartCrate) => void; onMakeCrate: () => void; onExport: (from?: Element) => void }) {
  const genres = useMemo(() => [...new Set(library.tracks.map((t) => t.proposed.genre.trim()).filter(Boolean))].sort((a, b) => a.localeCompare(b)), [library.tracks]);
  const num = (v: string) => Math.max(0, Number(v) || 0);
  const energies: Option<string>[] = [{ value: "0", label: "Any" }, ...Array.from({ length: 10 }, (_, i) => ({ value: String(i + 1), label: String(i + 1) }))];
  return (
    <div className="crate">
      <header className="crate__head">
        <input className="planner__title crate__title" value={crate.name} aria-label="Smart crate name" onChange={(e) => onChange({ ...crate, name: e.target.value })} spellCheck={false} />
        <span className="crate__count">{count === 1 ? "1 track matches" : `${count} tracks match`}</span>
        <Button disabled={!count} onClick={onMakeCrate} title="Smart crates go onto the stick as playlists with Apply. This makes a fixed copy as it is now.">
          Make Crate
        </Button>
        <Button icon="share" disabled={!count} onClick={(e) => onExport(e.currentTarget)} aria-label="Export for another DJ app" title="Export for Another DJ App…" />
      </header>
      <div className="crate__rules">
        <div className="crate__rule">
          <span>Genre</span>
          <Popup className="popup--leading" label="Genre" value={crate.genres[0] ?? ANY} options={[{ value: ANY, label: "Any Genre" }, ...[...new Set([...genres, ...crate.genres.slice(0, 1)])].map((g) => ({ value: g, label: g }))]} onChange={(g) => onChange({ ...crate, genres: g ? [g] : [] })} />
        </div>
        <div className="crate__rule">
          <span>Tempo</span>
          <TextField className="crate__number" inputMode="numeric" value={crate.bpmMin || ""} placeholder="Any" aria-label="Lowest BPM" onChange={(e) => onChange({ ...crate, bpmMin: num(e.target.value) })} />
          <span className="crate__to">to</span>
          <TextField className="crate__number" inputMode="numeric" value={crate.bpmMax || ""} placeholder="Any" aria-label="Highest BPM" onChange={(e) => onChange({ ...crate, bpmMax: num(e.target.value) })} />
          <span className="crate__unit">BPM</span>
        </div>
        <div className="crate__rule">
          <span>Energy</span>
          <Popup className="popup--leading" label="Lowest energy" value={String(crate.energyMin)} options={energies} onChange={(v) => onChange({ ...crate, energyMin: Number(v) })} />
          <span className="crate__to">to</span>
          <Popup className="popup--leading" label="Highest energy" value={String(crate.energyMax)} options={energies} onChange={(v) => onChange({ ...crate, energyMax: Number(v) })} />
        </div>
        <div className="crate__rule">
          <span>Key</span>
          <Popup className="popup--leading" label="Key" value={crate.keys[0] ?? ANY} options={[{ value: ANY, label: "Any Key" }, ...KEYS.map((k) => ({ value: k, label: keyLabel(k, notation) }))]} onChange={(k) => onChange({ ...crate, keys: k ? [k] : [] })} />
          <label className="crate__check">
            <input type="checkbox" className="toggle__box" checked={crate.keyNeighbours} disabled={!crate.keys.length} onChange={(e) => onChange({ ...crate, keyNeighbours: e.target.checked })} />
            <span>And keys that mix with it</span>
          </label>
        </div>
        <div className="crate__rule">
          <span>Year</span>
          <TextField className="crate__number" inputMode="numeric" value={crate.yearMin || ""} placeholder="Any" aria-label="From year" onChange={(e) => onChange({ ...crate, yearMin: num(e.target.value) })} />
          <span className="crate__to">to</span>
          <TextField className="crate__number" inputMode="numeric" value={crate.yearMax || ""} placeholder="Any" aria-label="To year" onChange={(e) => onChange({ ...crate, yearMax: num(e.target.value) })} />
        </div>
        <div className="crate__rule">
          <span>Added</span>
          <Popup className="popup--leading" label="Added" value={String(crate.addedDays)} options={ADDED} onChange={(v) => onChange({ ...crate, addedDays: Number(v) })} />
          <label className="crate__check">
            <input type="checkbox" className="toggle__box" checked={crate.favourites} onChange={(e) => onChange({ ...crate, favourites: e.target.checked })} />
            <span>Favourites only</span>
          </label>
        </div>
      </div>
    </div>
  );
}
