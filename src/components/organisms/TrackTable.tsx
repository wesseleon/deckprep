import { useEffect, useMemo, useRef, useState, type CSSProperties, type MouseEvent, type ReactNode } from "react";
import { formatDuration, keyLabel, needOf, type Settings, type Tags, type TrackItem } from "../../api";
import { groupOf, hasProblem, type GroupBy } from "../../filters";
import { player, usePlayer } from "../../player";
import { Icon, StatusDot, type Tone } from "../atoms";
import { CoverArt } from "../molecules";

type SortKey = "status" | "title" | "artist" | "album" | "genre" | "bpm" | "key" | "duration" | "format";

interface Props {
  tracks: TrackItem[];
  selected: Set<string>;
  onSelect: (ids: Set<string>, anchor?: string) => void;
  onMenu?: (t: TrackItem) => void;
  anchor: string | null;
  notation: Settings["keyNotation"];
  empty: string;
  /** Rows that just changed, highlighted for a moment. */
  flash?: Set<string>;
  group?: GroupBy;
}

const NEED: Record<string, { tone: Tone; label: string; rank: number }> = {
  process: { tone: "blue", label: "Needs processing for the players", rank: 0 },
  pending: { tone: "orange", label: "Has changes to write", rank: 1 },
  ready: { tone: "green", label: "Ready", rank: 3 },
};

function statusOf(t: TrackItem): { tone: Tone; label: string; rank: number } {
  if (t.skip) return { tone: "neutral", label: "Left out", rank: 4 };
  if (t.error) return { tone: "red", label: t.error, rank: -1 };
  return NEED[needOf(t)];
}

function formatLabel(t: TrackItem) {
  const f = (t.info.format || t.fileName.split(".").pop() || "").toUpperCase();
  return t.info.lossless ? `${f} ${t.info.bitDepth}/${Math.round(t.info.sampleRate / 100) / 10}` : `${f} ${t.info.bitrate || ""}`.trim();
}

const COLUMNS: { key: SortKey; label: string; className?: string }[] = [
  { key: "status", label: "", className: "cell--status" },
  { key: "title", label: "Title" },
  { key: "artist", label: "Artist" },
  { key: "album", label: "Album", className: "cell--album" },
  { key: "genre", label: "Genre", className: "cell--genre" },
  { key: "bpm", label: "BPM", className: "cell--number" },
  { key: "key", label: "Key" },
  { key: "duration", label: "Time", className: "cell--number" },
  { key: "format", label: "Format", className: "cell--format" },
];

function value(t: TrackItem, k: SortKey): string | number {
  switch (k) {
    case "status":
      return statusOf(t).rank;
    case "bpm":
      return t.proposed.bpm ?? 0;
    case "duration":
      return t.info.duration;
    case "format":
      return formatLabel(t);
    case "key":
      return t.proposed.key;
    default:
      return (t.proposed[k as keyof Tags] as string) || "";
  }
}

function Cell({ t, field, children, className }: { t: TrackItem; field: keyof Tags; children: ReactNode; className?: string }) {
  const was = t.current[field];
  const changed = (was ?? null) !== (t.proposed[field] ?? null);
  return (
    <span className={["cell", className, changed && "cell--changed"].filter(Boolean).join(" ")} title={changed ? `Was: ${was ?? "empty"}` : undefined}>
      {children}
    </span>
  );
}

export function TrackTable({ tracks, selected, onSelect, onMenu, anchor, notation, empty, flash, group = "none" }: Props) {
  const now = usePlayer();
  const [sort, setSort] = useState<{ key: SortKey; dir: 1 | -1 }>({ key: "status", dir: 1 });
  const scroller = useRef<HTMLDivElement>(null);
  const [scroll, setScroll] = useState(0);
  const [height, setHeight] = useState(600);
  const rowHeight = useMemo(() => parseFloat(getComputedStyle(document.documentElement).getPropertyValue("--row-height")) || 40, [document.documentElement.dataset.size]); // follows the system sidebar size

  const sorted = useMemo(() => {
    const out = [...tracks];
    out.sort((a, b) => {
      const x = value(a, sort.key);
      const y = value(b, sort.key);
      const c = typeof x === "number" && typeof y === "number" ? x - y : String(x).localeCompare(String(y), undefined, { numeric: true, sensitivity: "base" });
      return c * sort.dir || a.stickPath.localeCompare(b.stickPath);
    });
    // Grouped: sections in name order, the chosen sort inside each.
    if (group !== "none") out.sort((a, b) => groupOf(a, group).localeCompare(groupOf(b, group), undefined, { numeric: true, sensitivity: "base" }));
    return out;
  }, [tracks, sort, group]);
  /** Rows to draw: tracks, with a header before each section when grouped. */
  const rows = useMemo(() => {
    const out: ({ header: string; count: number } | { t: TrackItem; index: number })[] = [];
    let last: string | null = null;
    sorted.forEach((t, index) => {
      if (group !== "none") {
        const g = groupOf(t, group);
        if (g !== last) {
          out.push({ header: g, count: sorted.filter((x) => groupOf(x, group) === g).length });
          last = g;
        }
      }
      out.push({ t, index });
    });
    return out;
  }, [sorted, group]);

  useEffect(() => {
    const el = scroller.current;
    if (!el) return;
    const ro = new ResizeObserver(() => setHeight(el.clientHeight));
    ro.observe(el);
    return () => ro.disconnect();
  }, []);

  // Arrow keys move the selection; Cmd/Ctrl+A selects everything shown.
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const target = e.target as HTMLElement;
      if (target.closest("input, textarea, select, dialog")) return;
      if ((e.metaKey || e.ctrlKey) && e.key === "a") {
        e.preventDefault();
        onSelect(new Set(sorted.map((t) => t.id)));
      } else if (e.key === "ArrowDown" || e.key === "ArrowUp") {
        e.preventDefault();
        const i = sorted.findIndex((t) => t.id === anchor);
        const j = Math.max(0, Math.min(sorted.length - 1, i + (e.key === "ArrowDown" ? 1 : -1)));
        const t = sorted[j];
        if (!t) return;
        onSelect(e.shiftKey ? new Set([...selected, t.id]) : new Set([t.id]), t.id);
        const el = scroller.current;
        if (el) {
          const top = rows.findIndex((r) => "t" in r && r.t.id === t.id) * rowHeight;
          if (top < el.scrollTop) el.scrollTop = top;
          else if (top + rowHeight > el.scrollTop + el.clientHeight) el.scrollTop = top + rowHeight - el.clientHeight;
        }
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [sorted, rows, anchor, selected, onSelect, rowHeight]);

  // Space plays or pauses the selected track; Return plays it.
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if ((e.target as HTMLElement).closest("input, textarea, select, dialog, button")) return;
      const t = sorted.find((x) => x.id === anchor);
      if (e.key === " ") {
        e.preventDefault();
        if (now.track && (!t || now.track.id === t.id)) player.toggle();
        else if (t) player.play(t);
      } else if (e.key === "Enter" && t) player.play(t);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [sorted, anchor, now.track]);

  const click = (e: MouseEvent, t: TrackItem, index: number) => {
    if (e.button === 2 && selected.has(t.id)) return;
    if (e.shiftKey && anchor) {
      const a = sorted.findIndex((x) => x.id === anchor);
      const [from, to] = a < index ? [a, index] : [index, a];
      onSelect(new Set(sorted.slice(from, to + 1).map((x) => x.id)), anchor);
    } else if (e.metaKey || e.ctrlKey) {
      const next = new Set(selected);
      if (next.has(t.id)) next.delete(t.id);
      else next.add(t.id);
      onSelect(next, t.id);
    } else {
      onSelect(new Set([t.id]), t.id);
    }
  };

  const first = Math.max(0, Math.floor(scroll / rowHeight) - 10);
  const last = Math.min(rows.length, Math.ceil((scroll + height) / rowHeight) + 10);

  return (
    <div className="table" role="grid" aria-rowcount={sorted.length}>
      <div className="table__row table__row--header" role="row">
        {COLUMNS.map((c) => (
          <button
            key={c.key}
            type="button"
            role="columnheader"
            className={["cell", "cell--header", sort.key === c.key && c.label && "cell--sorted", c.className].filter(Boolean).join(" ")}
            onClick={() => setSort((s) => ({ key: c.key, dir: s.key === c.key ? (-s.dir as 1 | -1) : 1 }))}
            aria-sort={sort.key === c.key ? (sort.dir === 1 ? "ascending" : "descending") : undefined}
          >
            {c.key === "title" && <span className="cell--thumb-spacer" />}
            {c.label}
            {sort.key === c.key && c.label && <span className={sort.dir === 1 ? "sort sort--up" : "sort"}><Icon name="chevronDown" small /></span>}
          </button>
        ))}
      </div>
      <div className="table__body" ref={scroller} onScroll={(e) => setScroll(e.currentTarget.scrollTop)} onClick={(e) => e.target === e.currentTarget && onSelect(new Set())}>
        {sorted.length === 0 && <p className="table__empty">{empty}</p>}
        <div style={{ height: rows.length * rowHeight, position: "relative" }}>
          {/* As in Finder, the stripes go on below the last track. */}
          {sorted.length > 0 && rows.length * rowHeight < height && (
            <div className="table__fillers" aria-hidden="true" style={{ top: rows.length * rowHeight, height: height - rows.length * rowHeight }}>
              {Array.from({ length: Math.ceil(height / rowHeight) - rows.length + 1 }, (_, i) => rows.length + i).map((at) => (
                <div key={at} className={at % 2 === 1 ? "table__row table__row--filler table__row--alt" : "table__row table__row--filler"} style={{ transform: `translateY(${(at - rows.length) * rowHeight}px)` }} />
              ))}
            </div>
          )}
          {rows.slice(first, last).map((r, i) => {
            const at = first + i;
            if ("header" in r)
              return (
                <div key={`g:${r.header}`} role="row" className="table__group" style={{ transform: `translateY(${at * rowHeight}px)` }}>
                  {r.header} <span>{r.count}</span>
                </div>
              );
            const { t, index } = r;
            const playing = now.track?.id === t.id;
            const st = statusOf(t);
            const sel = selected.has(t.id);
            const selAt = (n: number) => {
              const o = rows[n];
              return !!o && !("header" in o) && selected.has(o.t.id);
            };
            return (
              <div
                key={t.id}
                role="row"
                aria-selected={sel}
                className={["table__row", sel && "table__row--selected", sel && selAt(at - 1) && "table__row--sel-above", sel && selAt(at + 1) && "table__row--sel-below", index % 2 === 1 && "table__row--alt", t.skip && "table__row--skipped", flash?.has(t.id) && "table__row--flash"].filter(Boolean).join(" ")}
                style={{ transform: `translateY(${at * rowHeight}px)` }}
                onMouseDown={(e) => click(e, t, index)}
                onDoubleClick={() => player.play(t)}
                onContextMenu={(e) => {
                  e.preventDefault();
                  onMenu?.(t);
                }}
              >
                <span className="cell cell--status">
                  {playing ? <Icon name={now.playing ? "volume" : "pause"} small label={now.playing ? "Playing" : "Paused"} /> : hasProblem(t) && !t.error ? <Icon name="alert" small label="Needs a look" /> : <StatusDot tone={st.tone} title={st.label} />}
                </span>
                <Cell t={t} field="title" className="cell--title">
                  <CoverArt art={t.proposedArt ?? t.currentArt} size="thumb" />
                  <span className="cell__text">{t.proposed.title || <span className="cell__placeholder">{t.fileName}</span>}</span>
                </Cell>
                <Cell t={t} field="artist">
                  <span className="cell__text">{t.proposed.artist}</span>
                </Cell>
                <Cell t={t} field="album" className="cell--album">
                  <span className="cell__text">{t.proposed.album}</span>
                </Cell>
                <Cell t={t} field="genre" className="cell--genre">
                  <span className="cell__text">{t.proposed.genre}</span>
                </Cell>
                <Cell t={t} field="bpm" className="cell--number">
                  {t.proposed.bpm ? t.proposed.bpm.toFixed(t.proposed.bpm % 1 ? 2 : 0) : ""}
                </Cell>
                <Cell t={t} field="key">
                  {t.proposed.key ? (
                    <span className="key-chip" style={keyChipStyle(t.proposed.key)}>
                      {keyLabel(t.proposed.key, notation)}
                    </span>
                  ) : (
                    ""
                  )}
                </Cell>
                <span className="cell cell--number">{formatDuration(t.info.duration)}</span>
                <span className={t.convertTo || t.fixExtension ? "cell cell--format cell--changed" : "cell cell--format"} title={t.convertTo ? `Becomes ${t.convertTo}` : t.fixExtension ? `Really ${t.fixExtension.toUpperCase()}: renamed on apply` : undefined}>
                  <span className="cell__text">{formatLabel(t)}</span>
                  {(t.convertTo || t.fixExtension) && <Icon name="convert" small />}
                </span>
              </div>
            );
          })}
        </div>
      </div>
    </div>
  );
}

/** The key's Camelot number picks its colour, so keys that mix well look alike. */
function keyChipStyle(camelot: string): CSSProperties {
  const n = parseInt(camelot, 10);
  return n >= 1 && n <= 12 ? ({ "--key-chip": `var(--key-${n})` } as CSSProperties) : {};
}
