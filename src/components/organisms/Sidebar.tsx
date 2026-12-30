import { useMemo, useState, type ReactNode } from "react";
import type { LibraryView, Volume } from "../../api";
import { folderTree, type Filter, type FolderNode } from "../../filters";
import { openUrl, revealItemInDir } from "@tauri-apps/plugin-opener";
import { popupMenu, revealLabel, type MenuEntry } from "../../contextMenu";
import { Button, Icon, type IconName } from "../atoms";

const platform = () => document.documentElement.dataset.platform ?? "linux";
const reveal = (path: string): MenuEntry => ({ text: revealLabel(platform()), action: () => void revealItemInDir(path).catch(() => {}) });

interface Props {
  volumes: Volume[];
  library: LibraryView | null;
  filter: Filter;
  counts: Record<"all" | "process" | "pending" | "ready" | "problems" | "duplicates", number>;
  onFilter: (f: Filter) => void;
  onOpen: (path: string) => void;
  onOpenFolder: () => void;
  onImport: () => void;
  onRemovePlaylist: (id: string) => void;
}

function Item({ icon, label, count, active, onClick, tone, trailing, depth = 0, leading, menu }: { icon: IconName; label: string; count?: number; active?: boolean; onClick: () => void; tone?: string; trailing?: ReactNode; depth?: number; leading?: ReactNode; menu?: MenuEntry[] }) {
  return (
    <li>
      <button
        type="button"
        className={active ? "sidebar__item sidebar__item--active" : "sidebar__item"}
        onClick={onClick}
        onContextMenu={(e) => {
          e.preventDefault();
          if (menu) popupMenu(menu).catch(() => {});
        }}
        style={depth ? { paddingInlineStart: `calc(var(--sidebar-indent) * ${depth} + var(--space-4))` } : undefined}>
        {leading}
        <span className={tone ? `sidebar__icon sidebar__icon--${tone}` : "sidebar__icon"}>
          <Icon name={icon} />
        </span>
        <span className="sidebar__label">{label}</span>
        {count !== undefined && count > 0 && <span key={count} className="sidebar__count">{count}</span>}
        {trailing}
      </button>
    </li>
  );
}

/** A folder and, when opened, the folders inside it. */
function FolderItem({ node, depth, filter, onFilter, open, toggle, root }: { node: FolderNode; depth: number; filter: Filter; onFilter: (f: Filter) => void; open: Set<string>; toggle: (p: string) => void; root: string | null }) {
  const expanded = open.has(node.path);
  return (
    <>
      <Item
        icon="folder"
        label={node.name}
        count={node.count}
        depth={depth}
        active={filter.kind === "folder" && filter.path === node.path}
        onClick={() => onFilter({ kind: "folder", path: node.path })}
        menu={[
          { text: "Show Tracks", action: () => onFilter({ kind: "folder", path: node.path }) },
          ...(node.children.length ? [{ text: expanded ? "Collapse" : "Expand", action: () => toggle(node.path) }] : []),
          ...(root ? ["-" as const, reveal(`${root}/${node.path}`)] : []),
        ]}
        leading={
          node.children.length ? (
            <span
              className={expanded ? "sidebar__disclosure sidebar__disclosure--open" : "sidebar__disclosure"}
              role="button"
              tabIndex={0}
              aria-label={expanded ? `Collapse ${node.name}` : `Expand ${node.name}`}
              aria-expanded={expanded}
              onClick={(e) => {
                e.stopPropagation();
                toggle(node.path);
              }}
            >
              <Icon name="chevron" small />
            </span>
          ) : (
            <span className="sidebar__disclosure" aria-hidden />
          )
        }
      />
      {expanded && node.children.map((c) => <FolderItem key={c.path} node={c} depth={depth + 1} filter={filter} onFilter={onFilter} open={open} toggle={toggle} root={root} />)}
    </>
  );
}

const SOURCE_ICON: Record<string, IconName> = { spotify: "spotify", soundcloud: "cloud", deezer: "list", stick: "list", folder: "folder" };

export function Sidebar({ volumes, library, filter, counts, onFilter, onOpen, onOpenFolder, onImport, onRemovePlaylist }: Props) {
  const folders = useMemo(() => (library ? folderTree(library.tracks) : []), [library]);
  const [open, setOpen] = useState<Set<string>>(new Set());
  const toggle = (p: string) => setOpen((o) => {
    const n = new Set(o);
    n.has(p) ? n.delete(p) : n.add(p);
    return n;
  });
  const is = (k: Filter["kind"], id?: string) => filter.kind === k && (k !== "playlist" || (filter.kind === "playlist" && filter.id === id));
  return (
    <nav className="sidebar" aria-label="Library">
      <div className="sidebar__drag" data-tauri-drag-region />
      <div className="sidebar__scroll">
        <h2 className="sidebar__heading">Devices</h2>
        <ul className="sidebar__list">
          {volumes.map((v) => (
            <Item key={v.path} icon="drive" label={v.name} active={library?.root === v.path} onClick={() => onOpen(v.path)} tone={v.hasExport ? "accent" : undefined} menu={[{ text: "Open", action: () => onOpen(v.path) }, "-", reveal(v.path)]} />
          ))}
          <Item icon="folder" label="Open Folder…" onClick={onOpenFolder} />
        </ul>

        {library && (
          <>
            <h2 className="sidebar__heading">Tracks</h2>
            <ul className="sidebar__list">
              <Item icon="music" label="All Tracks" count={counts.all} active={is("all")} onClick={() => onFilter({ kind: "all" })} />
              <Item icon="wave" label="Needs Processing" count={counts.process} active={is("process")} onClick={() => onFilter({ kind: "process" })} tone="blue" />
              <Item icon="edit" label="Changes to Write" count={counts.pending} active={is("pending")} onClick={() => onFilter({ kind: "pending" })} tone="orange" />
              <Item icon="check" label="Ready" count={counts.ready} active={is("ready")} onClick={() => onFilter({ kind: "ready" })} tone="green" />
              <Item icon="alert" label="Needs a Look" count={counts.problems} active={is("problems")} onClick={() => onFilter({ kind: "problems" })} tone="red" />
              <Item icon="duplicate" label="Duplicates" count={counts.duplicates} active={is("duplicates")} onClick={() => onFilter({ kind: "duplicates" })} />
            </ul>

            {folders.length > 0 && (
              <>
                <h2 className="sidebar__heading">Folders</h2>
                <ul className="sidebar__list">
                  {folders.map((f) => (
                    <FolderItem key={f.path} node={f} depth={0} filter={filter} onFilter={onFilter} open={open} toggle={toggle} root={library.root} />
                  ))}
                </ul>
              </>
            )}

            <div className="sidebar__heading-row">
              <h2 className="sidebar__heading">Playlists</h2>
              <Button variant="plain" icon="plus" onClick={onImport} title="Import a playlist from Spotify, Deezer or SoundCloud" aria-label="Import playlist" />
            </div>
            <ul className="sidebar__list">
              {library.playlists.map((p) => (
                <Item
                  key={p.id}
                  icon={SOURCE_ICON[p.source] ?? "list"}
                  label={p.name}
                  count={p.trackIds.length}
                  active={is("playlist", p.id)}
                  onClick={() => onFilter({ kind: "playlist", id: p.id })}
                  menu={[
                    { text: "Show Tracks", action: () => onFilter({ kind: "playlist", id: p.id }) },
                    ...(p.url ? [{ text: "Open Original Playlist", action: () => void openUrl(p.url!).catch(() => {}) }] : []),
                    ...(p.source !== "stick" && p.source !== "folder" ? ["-" as const, { text: "Remove Playlist", action: () => onRemovePlaylist(p.id) }] : []),
                  ]}
                  trailing={
                    p.source !== "stick" && p.source !== "folder" ? (
                      <span
                        className="sidebar__remove"
                        role="button"
                        tabIndex={0}
                        aria-label={`Remove ${p.name}`}
                        onClick={(e) => {
                          e.stopPropagation();
                          onRemovePlaylist(p.id);
                        }}
                      >
                        <Icon name="close" small />
                      </span>
                    ) : undefined
                  }
                />
              ))}
              {library.playlists.length === 0 && <li className="sidebar__empty">Import from Spotify, Deezer or SoundCloud to match covers and details.</li>}
            </ul>
          </>
        )}
      </div>
    </nav>
  );
}
