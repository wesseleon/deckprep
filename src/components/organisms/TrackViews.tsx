import type { ReactNode } from "react";
import { naturalCompare } from "../../text";
// The icon view (covers), as in Finder, and the player and path bars.
// The list view is TrackTable.
import { useEffect, useMemo, useRef, useState, type MouseEvent } from "react";
import { formatDuration, formatCue, hotCueStyle, HOT_CUE_LETTERS, keyLabel, type CuePoint, type Settings, type TrackItem } from "../../api";
import { grouped, type GroupBy } from "../../filters";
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
  onMenu?: (t: TrackItem) => void;
}

/** Click, Shift-click and Cmd/Ctrl-click, over tracks in the order shown. */
function useSelect(order: TrackItem[], p: ViewProps) {
  return (e: MouseEvent, t: TrackItem) => {
    if (e.button === 2 && p.selected.has(t.id)) return;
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
                onContextMenu={(e) => {
                  e.preventDefault();
                  p.onMenu?.(t);
                }}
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

function sortByTitle(ts: TrackItem[]) {
  return [...ts].sort((a, b) => naturalCompare(a.proposed.title || a.fileName, b.proposed.title || b.fileName));
}

/** Now playing, at the foot of the window. */
/** The position line under the song, as in Music: thin, thicker with a knob on hover. Dragging follows the pointer and seeks once on release. */
function Scrubber({ duration, cues = [] }: { duration: number; cues?: CuePoint[] }) {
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
        {duration > 0 &&
          cues
            .filter((c) => c.slot > 0 && c.ms / 1000 <= duration)
            .map((c) => {
              const letter = HOT_CUE_LETTERS[c.slot - 1];
              const label = `Hot cue ${letter} at ${formatCue(c.ms)}${c.comment ? ` · ${c.comment}` : ""}`;
              return (
                <button
                  key={c.slot}
                  type="button"
                  className="scrubber__cue"
                  style={{ ...hotCueStyle(c.slot), left: `${(c.ms / 1000 / duration) * 100}%` }}
                  aria-label={label}
                  title={label}
                  onPointerDown={(e) => e.stopPropagation()}
                  onClick={() => player.seek(c.ms / 1000)}
                />
              );
            })}
      </div>
      <span className="scrubber__time">-{formatDuration(Math.max(0, duration - shown)) || "0:00"}</span>
    </div>
  );
}

/** Now playing: a floating glass bar over the bottom of the list, as Music's mini player. */
/** `onShow`: the cover or title was clicked, to go to the track in the list. */
export function PlayerBar({ queue, onShow }: { queue: TrackItem[]; onShow?: (t: TrackItem) => void }) {
  const pl = usePlayer();
  useEffect(() => player.setQueue(queue), [queue]);
  if (!pl.track) return null;
  // The list's copy, so cues set while it plays show at once.
  const t = queue.find((q) => q.id === pl.track!.id) ?? pl.track;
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
      <button type="button" className="player__show" onClick={() => onShow?.(t)} aria-label="Show in the list" title="Show in the list">
        <CoverArt art={t.proposedArt ?? t.currentArt} size="thumb" />
      </button>
      <div className="player__now">
        <button type="button" className="player__meta player__show" onClick={() => onShow?.(t)} title="Show in the list">
          <span className="player__title">{t.proposed.title || t.fileName}</span>
          <span className="player__artist">{pl.error ?? t.proposed.artist}</span>
        </button>
        <Scrubber duration={pl.duration} cues={t.cues} />
      </div>
      <button type="button" className="player__button player__close" onClick={() => player.stop()} aria-label="Stop playing" title="Stop playing">
        <Icon name="close" small />
      </button>
    </div>
  );
}

/** Finder's path bar: where the selected track lives, from the stick down. Double-click a folder to show it. */
export function PathBar({ root, path, onFolder, onCopy, status }: { root: string; path: string; onFolder: (folder: string) => void; onCopy?: () => void; status?: ReactNode }) {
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
          <button type="button" className="pathbar__item pathbar__item--file" onClick={onCopy} title="Click to copy the file’s path">
            <Icon name="music" small />
            {file}
          </button>
        </span>
      )}
      {status && <span className="pathbar__status" role="status">{status}</span>}
    </nav>
  );
}
