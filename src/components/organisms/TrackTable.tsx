import { naturalCompare } from "../../text";
import { useEffect, useMemo, useRef, useState, type CSSProperties, type MouseEvent, type ReactNode } from "react";
import { formatDuration, keyLabel, needOf, type Settings, type Tags, type TrackItem } from "../../api";
import { groupOf, hasProblem, type GroupBy } from "../../filters";
import { player, usePlayer } from "../../player";
import { popupMenu } from "../../contextMenu";
import { Icon, StatusDot, type Tone } from "../atoms";
import { CoverArt } from "../molecules";
import { COLUMN_CHOICES, DEFAULT_COLUMNS, type ColumnKey } from "../../columns";

type SortKey = "status" | "title" | "artist" | ColumnKey;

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
  onFavorite?: (t: TrackItem) => void;
  /** The optional columns shown (Settings → columns); the defaults when not given. */
  columns?: string[];
  /** The header's menu changed which columns show. */
  onColumns?: (columns: string[]) => void;
  /** Scrolls this track into view, each time `n` changes. */
  reveal?: { id: string; n: number };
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

interface Column {
  key: SortKey;
  label: string;
  /** Its grid track: a width token or a share of the rest. */
  width: string;
  className?: string;
  /** The header's tooltip, when the label is short. */
  title?: string;
  /** Its name in the header's menu, when the label is short. */
  menu?: string;
  /** Can be turned off from the header's menu. */
  optional?: boolean;
  /** Dropped when the list is narrower than this (px), to keep titles readable. */
  hideBelow?: number;
}

const COLUMNS: Column[] = [
  { key: "status", label: "", width: "var(--col-status)", className: "cell--status" },
  { key: "title", label: "Title", width: "minmax(0, 2.6fr)" },
  { key: "artist", label: "Artist", width: "minmax(0, 1.5fr)" },
  { key: "album", label: "Album", width: "minmax(0, 1.4fr)", className: "cell--album", optional: true, hideBelow: 820 },
  { key: "albumArtist", label: "Album Artist", width: "minmax(0, 1.2fr)", optional: true, hideBelow: 860 },
  { key: "remixer", label: "Remixer", width: "minmax(0, 1fr)", optional: true, hideBelow: 860 },
  { key: "genre", label: "Genre", width: "minmax(0, 1fr)", className: "cell--genre", optional: true, hideBelow: 980 },
  { key: "label", label: "Label", width: "minmax(0, 1fr)", optional: true, hideBelow: 900 },
  { key: "year", label: "Year", width: "var(--col-number)", className: "cell--number", optional: true },
  { key: "trackNumber", label: "#", menu: "Track Number", title: "Track number", width: "var(--col-number)", className: "cell--number", optional: true },
  { key: "bpm", label: "BPM", width: "var(--col-number)", className: "cell--number", optional: true },
  { key: "key", label: "Key", width: "var(--col-key)", optional: true },
  { key: "energy", label: "Energy", width: "var(--col-energy)", className: "cell--number", title: "Energy from the audio, 1 (calm) to 10 (peak time)", optional: true, hideBelow: 900 },
  { key: "lufs", label: "LUFS", menu: "Loudness (LUFS)", width: "var(--col-lufs)", className: "cell--number", title: "Loudness in LUFS. Closer to 0 is louder.", optional: true, hideBelow: 940 },
  { key: "cues", label: "Cues", menu: "Hot Cues", title: "Hot cues set", width: "var(--col-number)", className: "cell--number", optional: true },
  { key: "duration", label: "Time", width: "var(--col-time)", className: "cell--number", optional: true },
  { key: "format", label: "Format", width: "var(--col-format)", className: "cell--format", optional: true, hideBelow: 620 },
  { key: "bitrate", label: "Bit Rate", width: "var(--col-rate)", className: "cell--number", optional: true },
  { key: "sampleRate", label: "Sample Rate", width: "var(--col-rate)", className: "cell--number", optional: true },
  { key: "size", label: "Size", width: "var(--col-size)", className: "cell--number", optional: true },
  { key: "comment", label: "Comment", width: "minmax(0, 1.4fr)", optional: true, hideBelow: 900 },
  { key: "isrc", label: "ISRC", width: "var(--col-isrc)", optional: true },
  { key: "folder", label: "Folder", width: "minmax(0, 1fr)", optional: true, hideBelow: 760 },
  { key: "fileName", label: "File Name", width: "minmax(0, 1.6fr)", optional: true, hideBelow: 760 },
];
// Every choice Settings offers has a column here, in the same order.
COLUMN_CHOICES.forEach((c, i) => console.assert(COLUMNS.filter((x) => x.optional)[i]?.key === c.key, `column ${c.key}`));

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
    case "energy":
      return t.analysis?.energy ?? 0;
    case "lufs":
      return t.analysis?.lufs ?? -99;
    case "year":
    case "trackNumber":
      return t.proposed[k] ?? 0;
    case "cues":
      return t.cues.length;
    case "bitrate":
      return t.info.bitrate;
    case "sampleRate":
      return t.info.sampleRate;
    case "size":
      return t.info.size;
    case "folder":
      return t.folder;
    case "fileName":
      return t.fileName;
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

export function TrackTable({ tracks, selected, onSelect, onMenu, anchor, notation, empty, flash, group = "none", onFavorite, columns: shownColumns, onColumns, reveal }: Props) {
  const now = usePlayer();
  const [sort, setSort] = useState<{ key: SortKey; dir: 1 | -1 }>({ key: "status", dir: 1 });
  const scroller = useRef<HTMLDivElement>(null);
  const [scroll, setScroll] = useState(0);
  const [height, setHeight] = useState(600);
  const [width, setWidth] = useState(1000);
  const shown = useMemo(() => new Set<string>(shownColumns ?? DEFAULT_COLUMNS), [shownColumns]);
  const columns = COLUMNS.filter((c) => (!c.optional || shown.has(c.key)) && !(c.hideBelow && width < c.hideBelow));
  const template = columns.map((c) => c.width).join(" ");
  // Right-click the header to choose columns, as in Finder and Music.
  const columnMenu = () =>
    popupMenu(
      COLUMNS.filter((c) => c.optional).map((c) => ({
        text: c.menu ?? c.label,
        checked: shown.has(c.key),
        action: () => onColumns?.(COLUMNS.filter((x) => x.optional && (x.key === c.key ? !shown.has(x.key) : shown.has(x.key))).map((x) => x.key)),
      })),
    ).catch(() => {});
  const rowHeight = useMemo(() => parseFloat(getComputedStyle(document.documentElement).getPropertyValue("--row-height")) || 40, [document.documentElement.dataset.size]); // follows the system sidebar size

  const sorted = useMemo(() => {
    const out = [...tracks];
    out.sort((a, b) => {
      const x = value(a, sort.key);
      const y = value(b, sort.key);
      const c = typeof x === "number" && typeof y === "number" ? x - y : naturalCompare(String(x), String(y));
      return c * sort.dir || naturalCompare(a.stickPath, b.stickPath);
    });
    // Grouped: sections in name order, the chosen sort inside each.
    if (group !== "none") out.sort((a, b) => naturalCompare(groupOf(a, group), groupOf(b, group)));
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
    const ro = new ResizeObserver(() => {
      setHeight(el.clientHeight);
      setWidth(el.clientWidth);
    });
    ro.observe(el);
    return () => ro.disconnect();
  }, []);

  // Go to a track asked for (the play bar's title): centred, as Music does.
  useEffect(() => {
    const el = scroller.current;
    if (!reveal || !el) return;
    const at = rows.findIndex((r) => "t" in r && r.t.id === reveal.id);
    if (at >= 0) el.scrollTo({ top: Math.max(0, at * rowHeight - (el.clientHeight - rowHeight) / 2), behavior: "smooth" });
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [reveal?.n, rows.length]);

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
    <div className="table" role="grid" aria-rowcount={sorted.length} style={{ "--table-columns": template } as CSSProperties}>
      <div
        className="table__row table__row--header"
        role="row"
        onContextMenu={(e) => {
          e.preventDefault();
          columnMenu();
        }}
      >
        {columns.map((c) => (
          <button
            key={c.key}
            type="button"
            role="columnheader"
            className={["cell", "cell--header", sort.key === c.key && c.label && "cell--sorted", c.className].filter(Boolean).join(" ")}
            title={c.title}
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
                {columns.map((c) => (
                  <RowCell key={c.key} column={c.key} t={t} notation={notation} playing={playing ? (now.playing ? "playing" : "paused") : null} status={st} onFavorite={onFavorite} />
                ))}
              </div>
            );
          })}
        </div>
      </div>
    </div>
  );
}

/** One cell of a row, by column. */
function RowCell({ column, t, notation, playing, status, onFavorite }: { column: SortKey; t: TrackItem; notation: Settings["keyNotation"]; playing: "playing" | "paused" | null; status: { tone: Tone; label: string }; onFavorite?: (t: TrackItem) => void }) {
  switch (column) {
    case "status":
      return (
        <span className="cell cell--status">
          {playing ? <Icon name={playing === "playing" ? "volume" : "pause"} small label={playing === "playing" ? "Playing" : "Paused"} /> : hasProblem(t) && !t.error ? <Icon name="alert" small label="Needs a look" /> : <StatusDot tone={status.tone} title={status.label} />}
        </span>
      );
    case "title":
      return (
        <Cell t={t} field="title" className="cell--title">
          <CoverArt art={t.proposedArt ?? t.currentArt} size="thumb" />
          <span className="cell__text">{t.proposed.title || <span className="cell__placeholder">{t.fileName}</span>}</span>
          {onFavorite && (
            <button
              type="button"
              className={t.favorite ? "cell__fav cell__fav--on" : "cell__fav"}
              aria-pressed={t.favorite}
              aria-label={t.favorite ? "Favourite" : "Mark as Favourite"}
              title={t.favorite ? "Favourite: five stars and in “Favourites” on the players. Click to remove." : "Mark as Favourite"}
              onMouseDown={(e) => e.stopPropagation()}
              onDoubleClick={(e) => e.stopPropagation()}
              onClick={() => onFavorite(t)}
            >
              <Icon name={t.favorite ? "heartFill" : "heart"} small />
            </button>
          )}
        </Cell>
      );
    case "artist":
    case "album":
    case "genre":
      return (
        <Cell t={t} field={column} className={column === "artist" ? undefined : `cell--${column}`}>
          <span className="cell__text">{t.proposed[column]}</span>
        </Cell>
      );
    case "bpm":
      return (
        <Cell t={t} field="bpm" className="cell--number">
          {t.proposed.bpm ? t.proposed.bpm.toFixed(t.proposed.bpm % 1 ? 2 : 0) : ""}
        </Cell>
      );
    case "key":
      return (
        <Cell t={t} field="key">
          {t.proposed.key ? (
            <span className="key-chip" style={keyChipStyle(t.proposed.key)}>
              {keyLabel(t.proposed.key, notation)}
            </span>
          ) : (
            ""
          )}
        </Cell>
      );
    case "energy":
      return <span className="cell cell--number">{t.analysis?.energy || ""}</span>;
    case "albumArtist":
    case "remixer":
    case "label":
    case "comment":
    case "isrc":
      return (
        <Cell t={t} field={column}>
          <span className="cell__text">{t.proposed[column]}</span>
        </Cell>
      );
    case "year":
    case "trackNumber":
      return (
        <Cell t={t} field={column} className="cell--number">
          {t.proposed[column] ?? ""}
        </Cell>
      );
    case "cues":
      return <span className="cell cell--number">{t.cues.length || ""}</span>;
    case "bitrate":
      return <span className="cell cell--number">{t.info.bitrate ? `${t.info.bitrate} kbps` : ""}</span>;
    case "sampleRate":
      return <span className="cell cell--number">{t.info.sampleRate ? `${Math.round(t.info.sampleRate / 100) / 10} kHz` : ""}</span>;
    case "size":
      return <span className="cell cell--number">{formatSize(t.info.size)}</span>;
    case "folder":
      return (
        <span className="cell">
          <span className="cell__text">{t.folder}</span>
        </span>
      );
    case "fileName":
      return (
        <span className="cell" title={t.stickPath}>
          <span className="cell__text">{t.fileName}</span>
        </span>
      );
    case "lufs":
      return <span className="cell cell--number">{t.analysis?.lufs != null ? t.analysis.lufs.toFixed(1) : ""}</span>;
    case "duration":
      return <span className="cell cell--number">{formatDuration(t.info.duration)}</span>;
    case "format":
      return (
        <span className={t.convertTo || t.fixExtension ? "cell cell--format cell--changed" : "cell cell--format"} title={t.convertTo ? `Becomes ${t.convertTo}` : t.fixExtension ? `Really ${t.fixExtension.toUpperCase()}: renamed on apply` : undefined}>
          <span className="cell__text">{formatLabel(t)}</span>
          {(t.convertTo || t.fixExtension) && <Icon name="convert" small />}
        </span>
      );
  }
}

/** 9.4 MB, as Finder writes sizes. */
function formatSize(bytes: number) {
  return bytes ? `${(bytes / 1_000_000).toFixed(bytes < 10_000_000 ? 1 : 0)} MB` : "";
}

/** The key's Camelot number picks its colour, so keys that mix well look alike. */
export function keyChipStyle(camelot: string): CSSProperties {
  const n = parseInt(camelot, 10);
  return n >= 1 && n <= 12 ? ({ "--key-chip": `var(--key-${n})` } as CSSProperties) : {};
}
