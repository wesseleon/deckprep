// The other ways to see the tracks, as in Finder: icons (covers), columns (by folder) and gallery.
// The list view is TrackTable.
import { useEffect, useMemo, useRef, useState, type MouseEvent } from "react";
import { formatDuration, keyLabel, type Settings, type TrackItem } from "../../api";
import { folderOf, folderTree, grouped, type FolderNode, type GroupBy } from "../../filters";
import { player, usePlayer, usePlayerTime } from "../../player";
import { Icon } from "../atoms";
import { CoverArt } from "../molecules";

interface ViewProps {
  tracks: TrackItem[];
  selected: Set<string>;
  anchor: string | null;
  onSelect: (ids: Set<string>, anchor?: string) => void;
  notation: Settings["keyNotation"];
  empty: string;
  group: GroupBy;
}

/** Click, Shift-click and Cmd/Ctrl-click, over tracks in the order shown. */
function useSelect(order: TrackItem[], p: ViewProps) {
  return (e: MouseEvent, t: TrackItem) => {
    if (e.shiftKey && p.anchor) {
      const a = order.findIndex((x) => x.id === p.anchor);
      const b = order.findIndex((x) => x.id === t.id);
      const [from, to] = a < b ? [a, b] : [b, a];
      p.onSelect(new Set(order.slice(from, to + 1).map((x) => x.id)), p.anchor);
    } else if (e.metaKey || e.ctrlKey) {
      const next = new Set(p.selected);
      next.has(t.id) ? next.delete(t.id) : next.add(t.id);
      p.onSelect(next, t.id);
    } else p.onSelect(new Set([t.id]), t.id);
  };
}

function PlayBadge({ t }: { t: TrackItem }) {
  const pl = usePlayer();
  const on = pl.track?.id === t.id && pl.playing;
  return (
    <button
      type="button"
      className={on ? "play-badge play-badge--on" : "play-badge"}
      aria-label={on ? `Pause ${t.proposed.title}` : `Play ${t.proposed.title}`}
      onMouseDown={(e) => e.stopPropagation()}
      onClick={(e) => {
        e.stopPropagation();
        player.play(t);
      }}
    >
      <Icon name={on ? "pause" : "play"} small />
    </button>
  );
}

export function TrackGrid(p: ViewProps) {
  const sections = useMemo(() => grouped(sortByTitle(p.tracks), p.group), [p.tracks, p.group]);
  const order = sections.flatMap((s) => s.tracks);
  const click = useSelect(order, p);
  if (!p.tracks.length) return <p className="table__empty">{p.empty}</p>;
  return (
    <div className="grid-view" onMouseDown={(e) => e.target === e.currentTarget && p.onSelect(new Set())}>
      {sections.map((s) => (
        <section key={s.name} className="grid-view__section">
          {s.name && <h3 className="group-header">{s.name} <span>{s.tracks.length}</span></h3>}
          <div className="grid-view__items" role="listbox" aria-multiselectable>
            {s.tracks.map((t) => (
              <div
                key={t.id}
                role="option"
                aria-selected={p.selected.has(t.id)}
                className={p.selected.has(t.id) ? "tile-item tile-item--selected" : "tile-item"}
                onMouseDown={(e) => click(e, t)}
                onDoubleClick={() => player.play(t)}
              >
                <span className="tile-item__art">
                  <CoverArt art={t.proposedArt ?? t.currentArt} size="small" />
                  <PlayBadge t={t} />
                </span>
                <span className="tile-item__title">
                  <span className="tile-item__name">{t.proposed.title || t.fileName}</span>
                </span>
                <span className="tile-item__sub">{[t.proposed.artist, t.proposed.key && keyLabel(t.proposed.key, p.notation), t.proposed.bpm && Math.round(t.proposed.bpm)].filter(Boolean).join(" · ")}</span>
              </div>
            ))}
          </div>
        </section>
      ))}
    </div>
  );
}

export function TrackColumns(p: ViewProps) {
  const tree = useMemo(() => folderTree(p.tracks), [p.tracks]);
  const [path, setPath] = useState<string[]>([]);
  // Columns of folders down the chosen path, then the tracks right in the last folder.
  const cols: FolderNode[][] = [tree];
  let node: FolderNode | undefined;
  for (const name of path) {
    node = cols[cols.length - 1].find((n) => n.name === name);
    if (!node) break;
    if (node.children.length) cols.push(node.children);
  }
  const here = node?.path;
  // Node paths are full folder paths; at the top, the files loose in the root (or in Contents).
  const files = sortByTitle(p.tracks.filter((t) => (here === undefined ? /^(contents)?$/i.test(folderOf(t)) : folderOf(t) === here)));
  const click = useSelect(files, p);
  if (!p.tracks.length) return <p className="table__empty">{p.empty}</p>;
  return (
    <div className="columns-view">
      {cols.map((list, depth) => (
        <ul key={depth} className="columns-view__col" role="listbox" aria-label={depth ? path[depth - 1] : "Folders"}>
          {list.map((n) => (
            <li key={n.path}>
              <button
                type="button"
                className={path[depth] !== n.name ? "col-row" : depth === path.length - 1 && !files.some((t) => p.selected.has(t.id)) ? "col-row col-row--selected" : "col-row col-row--open"}
                onClick={() => setPath([...path.slice(0, depth), n.name])}
                title={`${n.count} tracks`}
              >
                <Icon name="folderFill" />
                <span className="col-row__name">{n.name}</span>
                <Icon name="chevron" small />
              </button>
            </li>
          ))}
        </ul>
      ))}
      <ul className="columns-view__col columns-view__col--files" role="listbox" aria-multiselectable>
        {files.map((t) => (
          <li key={t.id}>
            <div
              role="option"
              aria-selected={p.selected.has(t.id)}
              className={p.selected.has(t.id) ? "col-row col-row--selected" : "col-row"}
              onMouseDown={(e) => click(e, t)}
              onDoubleClick={() => player.play(t)}
            >
              <CoverArt art={t.proposedArt ?? t.currentArt} size="thumb" />
              <span className="col-row__name">{t.proposed.title || t.fileName}</span>
            </div>
          </li>
        ))}
        {!files.length && <li className="columns-view__hint">Choose a folder.</li>}
      </ul>
    </div>
  );
}

export function TrackGallery(p: ViewProps) {
  const order = useMemo(() => sortByTitle(p.tracks), [p.tracks]);
  const click = useSelect(order, p);
  const current = order.find((t) => t.id === p.anchor && p.selected.has(t.id)) ?? order[0];
  // As in Finder, the gallery always has its shown item selected.
  useEffect(() => {
    if (current && !p.selected.has(current.id)) p.onSelect(new Set([current.id]), current.id);
  }, [current?.id]);
  if (!current) return <p className="table__empty">{p.empty}</p>;
  const i = order.indexOf(current);
  const step = (d: number) => {
    const t = order[Math.max(0, Math.min(order.length - 1, i + d))];
    if (t) p.onSelect(new Set([t.id]), t.id);
  };
  return (
    <div
      className="gallery-view"
      tabIndex={0}
      onKeyDown={(e) => {
        if (e.key === "ArrowRight") step(1);
        if (e.key === "ArrowLeft") step(-1);
      }}
    >
      <div className="gallery-view__stage">
        <span className="gallery-view__art" onDoubleClick={() => player.play(current)}>
          <CoverArt art={current.proposedArt ?? current.currentArt} />
          <PlayBadge t={current} />
        </span>
        <div className="gallery-view__meta">
          <strong>{current.proposed.title || current.fileName}</strong>
          <span>{current.proposed.artist}</span>
          <span className="gallery-view__facts">{[current.proposed.bpm && `${Math.round(current.proposed.bpm)} BPM`, current.proposed.key && keyLabel(current.proposed.key, p.notation), formatDuration(current.info.duration)].filter(Boolean).join(" · ")}</span>
        </div>
      </div>
      <div className="gallery-view__strip" role="listbox">
        {order.map((t) => (
          <button
            key={t.id}
            type="button"
            role="option"
            aria-selected={t.id === current.id}
            className={t.id === current.id ? "strip-item strip-item--current" : "strip-item"}
            onMouseDown={(e) => click(e, t)}
            onDoubleClick={() => player.play(t)}
            ref={(el) => {
              if (el && t.id === current.id) el.scrollIntoView({ block: "nearest", inline: "nearest" });
            }}
            title={t.proposed.title}
          >
            <CoverArt art={t.proposedArt ?? t.currentArt} size="thumb" />
          </button>
        ))}
      </div>
    </div>
  );
}

function sortByTitle(ts: TrackItem[]) {
  return [...ts].sort((a, b) => (a.proposed.title || a.fileName).localeCompare(b.proposed.title || b.fileName, undefined, { numeric: true, sensitivity: "base" }));
}

/** Now playing, at the foot of the window. */
/** The position line under the song, as in Music: thin, thicker with a knob on hover. Dragging follows the pointer and seeks once on release. */
function Scrubber({ duration }: { duration: number }) {
  const time = usePlayerTime();
  const [drag, setDrag] = useState<number | null>(null);
  const bar = useRef<HTMLDivElement>(null);
  const at = (x: number) => {
    const r = bar.current!.getBoundingClientRect();
    return Math.max(0, Math.min(1, (x - r.left) / r.width)) * duration;
  };
  const shown = drag ?? time;
  const pct = duration ? (shown / duration) * 100 : 0;
  return (
    <div className="scrubber">
      <span className="scrubber__time">{formatDuration(shown) || "0:00"}</span>
      <div
        ref={bar}
        className={drag === null ? "scrubber__track" : "scrubber__track scrubber__track--active"}
        role="slider"
        tabIndex={0}
        aria-label="Position"
        aria-valuemin={0}
        aria-valuemax={Math.round(duration)}
        aria-valuenow={Math.round(shown)}
        aria-valuetext={formatDuration(shown)}
        style={{ ["--fill" as string]: `${pct}%` }}
        onPointerDown={(e) => {
          e.currentTarget.setPointerCapture(e.pointerId);
          const s = at(e.clientX);
          setDrag(s);
          player.scrub(s);
        }}
        onPointerMove={(e) => {
          if (drag === null) return;
          const s = at(e.clientX);
          setDrag(s);
          player.scrub(s);
        }}
        onPointerUp={(e) => {
          if (drag === null) return;
          player.seek(at(e.clientX));
          setDrag(null);
        }}
        onPointerCancel={() => setDrag(null)}
        onKeyDown={(e) => {
          const d = e.key === "ArrowRight" ? 5 : e.key === "ArrowLeft" ? -5 : 0;
          if (d) {
            e.preventDefault();
            player.seek(time + d);
          }
        }}
      >
        <span className="scrubber__fill" />
        <span className="scrubber__knob" />
      </div>
      <span className="scrubber__time">-{formatDuration(Math.max(0, duration - shown)) || "0:00"}</span>
    </div>
  );
}

/** Now playing: a floating glass bar over the bottom of the list, as Music's mini player. */
export function PlayerBar({ queue }: { queue: TrackItem[] }) {
  const pl = usePlayer();
  useEffect(() => player.setQueue(queue), [queue]);
  if (!pl.track) return null;
  const t = pl.track;
  return (
    <div className="player" role="region" aria-label="Now playing">
      <div className="player__transport">
        <button type="button" className="player__button" onClick={() => player.step(-1)} aria-label="Previous" title="Previous">
          <Icon name="previous" small />
        </button>
        <button type="button" className="player__button player__button--main" onClick={() => player.toggle()} aria-label={pl.playing ? "Pause" : "Play"} title={pl.playing ? "Pause" : "Play"}>
          <Icon name={pl.playing ? "pause" : "play"} />
        </button>
        <button type="button" className="player__button" onClick={() => player.step(1)} disabled={!player.canStep(1)} aria-label="Next" title="Next">
          <Icon name="next" small />
        </button>
      </div>
      <CoverArt art={t.proposedArt ?? t.currentArt} size="thumb" />
      <div className="player__now">
        <div className="player__meta">
          <span className="player__title">{t.proposed.title || t.fileName}</span>
          <span className="player__artist">{pl.error ?? t.proposed.artist}</span>
        </div>
        <Scrubber duration={pl.duration} />
      </div>
      <button type="button" className="player__button" onClick={() => player.stop()} aria-label="Stop playing" title="Stop playing">
        <Icon name="close" small />
      </button>
    </div>
  );
}

/** Finder's path bar: where the selected track lives, from the stick down. Double-click a folder to show it. */
export function PathBar({ root, path, onFolder }: { root: string; path: string; onFolder: (folder: string) => void }) {
  const parts = path.split("/").filter(Boolean);
  const file = parts.length && /\.[a-z0-9]{2,5}$/i.test(parts[parts.length - 1]) ? parts.pop() : undefined;
  return (
    <nav className="pathbar" aria-label="Path">
      <span className="pathbar__item">
        <Icon name="drive" small />
        {root}
      </span>
      {parts.map((p, i) => (
        <span key={i} className="pathbar__step">
          <Icon name="chevron" small />
          <button type="button" className="pathbar__item" onDoubleClick={() => onFolder(parts.slice(0, i + 1).join("/"))} title="Double-click to show this folder">
            <Icon name="folder" small />
            {p}
          </button>
        </span>
      ))}
      {file && (
        <span className="pathbar__step">
          <Icon name="chevron" small />
          <span className="pathbar__item">
            <Icon name="music" small />
            {file}
          </span>
        </span>
      )}
    </nav>
  );
}
