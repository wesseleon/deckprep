import { useMemo, useState, type ReactNode, type CSSProperties, type MouseEvent } from "react";
import type { LibraryView, Planner, Volume } from "../../api";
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
  counts: Record<"all" | "process" | "pending" | "ready" | "problems" | "duplicates" | "favorites" | "quality", number>;
  onFilter: (f: Filter) => void;
  onOpen: (path: string) => void;
  onOpenFolder: () => void;
  onImport: () => void;
  onRemovePlaylist: (id: string) => void;
  onPlaySet: (id: string) => void;
  planner: Planner | null;
  onNew: (kind: PlanKind) => void;
  onDelete: (kind: PlanKind, id: string) => void;
  onMakeCrate: (kind: PlanKind, id: string) => void;
  onPlayIds: (ids: string[]) => void;
}

export type PlanKind = "set" | "gig" | "crate";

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
        style={depth ? ({ "--sidebar-row-start": `calc(var(--sidebar-indent) * ${depth} + var(--space-4))` } as CSSProperties) : undefined}>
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
          ) : undefined
        }
      />
      {expanded && node.children.map((c) => <FolderItem key={c.path} node={c} depth={depth + 1} filter={filter} onFilter={onFilter} open={open} toggle={toggle} root={root} />)}
    </>
  );
}

const SOURCE_ICON: Record<string, IconName> = { spotify: "spotify", soundcloud: "cloud", deezer: "list", stick: "list", folder: "folder", gig: "gig", smart: "smart" };

const COLLAPSED_KEY = "sidebar-collapsed";

function useCollapsed() {
  const [collapsed, setCollapsed] = useState<Set<string>>(() => new Set(JSON.parse(localStorage.getItem(COLLAPSED_KEY) ?? "[]")));
  const flip = (name: string) =>
    setCollapsed((c) => {
      const n = new Set(c);
      n.has(name) ? n.delete(name) : n.add(name);
      localStorage.setItem(COLLAPSED_KEY, JSON.stringify([...n]));
      return n;
    });
  return [collapsed, flip] as const;
}

function Section({ title, collapsed, onToggle, action, children }: { title: string; collapsed: boolean; onToggle: () => void; action?: ReactNode; children: ReactNode }) {
  return (
    <section className={collapsed ? "sidebar__section sidebar__section--collapsed" : "sidebar__section"}>
      <div className="sidebar__heading-row">
        <button type="button" className="sidebar__heading sidebar__heading--toggle" onClick={onToggle} aria-expanded={!collapsed} title={collapsed ? `Show ${title}` : `Hide ${title}`}>
          <h2>{title}</h2>
          <span className="sidebar__heading-chevron" aria-hidden>
            <Icon name="chevron" small />
          </span>
        </button>
        {action}
      </div>
      <div className="sidebar__section-body" inert={collapsed}>
        <div>{children}</div>
      </div>
    </section>
  );
}

export function Sidebar({ volumes, library, filter, counts, onFilter, onOpen, onOpenFolder, onImport, onRemovePlaylist, onPlaySet, planner, onNew, onDelete, onMakeCrate, onPlayIds }: Props) {
  const folders = useMemo(() => (library ? folderTree(library.tracks) : []), [library]);
  const [open, setOpen] = useState<Set<string>>(new Set());
  const toggle = (p: string) => setOpen((o) => {
    const n = new Set(o);
    n.has(p) ? n.delete(p) : n.add(p);
    return n;
  });
  const [collapsed, flip] = useCollapsed();
  const sec = (title: string) => ({ title, collapsed: collapsed.has(title), onToggle: () => flip(title) });
  const is = (k: Filter["kind"], id?: string) => filter.kind === k && (id === undefined || ("id" in filter && filter.id === id));
  // A smart crate is also a playlist on the stick once applied: list it once, as the crate.
  const crateNames = new Set(planner?.crates.map((c) => c.name) ?? []);
  const playlists = library?.playlists.filter((p) => !(p.source === "stick" && crateNames.has(p.name))) ?? [];
  const newMenu = (entries: MenuEntry[]) => (e: MouseEvent) => void popupMenu(entries, e.currentTarget).catch(() => {});
  return (
    <nav className="sidebar" aria-label="Library">
      <div className="sidebar__drag" data-tauri-drag-region />
      <div className="sidebar__scroll">
        <Section {...sec("Devices")}>
        <ul className="sidebar__list">
          {volumes.map((v) => (
            <Item key={v.path} icon="drive" label={v.name} active={library?.root === v.path} onClick={() => onOpen(v.path)} tone={v.hasExport ? "accent" : undefined} menu={[{ text: "Open", action: () => onOpen(v.path) }, "-", reveal(v.path)]} />
          ))}
          <Item icon="folder" label="Open Folder…" onClick={onOpenFolder} />
        </ul>
        </Section>

        {library && (
          <>
            <Section {...sec("Tracks")}>
            <ul className="sidebar__list">
              <Item icon="music" label="All Tracks" count={counts.all} active={is("all")} onClick={() => onFilter({ kind: "all" })} />
              <Item icon="wave" label="Needs Processing" count={counts.process} active={is("process")} onClick={() => onFilter({ kind: "process" })} />
              <Item icon="edit" label="Changes to Write" count={counts.pending} active={is("pending")} onClick={() => onFilter({ kind: "pending" })} />
              <Item icon="check" label="Ready" count={counts.ready} active={is("ready")} onClick={() => onFilter({ kind: "ready" })} />
              <Item icon="alert" label="Needs a Look" count={counts.problems} active={is("problems")} onClick={() => onFilter({ kind: "problems" })} />
              <Item icon="duplicate" label="Duplicates" count={counts.duplicates} active={is("duplicates")} onClick={() => onFilter({ kind: "duplicates" })} />
              <Item icon="seal" label="Quality Check" count={counts.quality} active={is("quality")} onClick={() => onFilter({ kind: "quality" })} />
              <Item icon="heart" label="Favourites" count={counts.favorites} active={is("favorites")} onClick={() => onFilter({ kind: "favorites" })} />
              <Item icon="chart" label="Stats" active={is("stats")} onClick={() => onFilter({ kind: "stats" })} />
            </ul>
            </Section>

            {folders.length > 0 && (
              <>
                <Section {...sec("Folders")}>
                <ul className="sidebar__list">
                  {folders.map((f) => (
                    <FolderItem key={f.path} node={f} depth={0} filter={filter} onFilter={onFilter} open={open} toggle={toggle} root={library.root} />
                  ))}
                </ul>
                </Section>
              </>
            )}

            <Section {...sec("Sets & Gigs")} action={<Button variant="plain" icon="plus" onClick={newMenu([{ text: "New Set", action: () => onNew("set") }, { text: "New Gig", action: () => onNew("gig") }])} title="New set or gig" aria-label="New set or gig" />}>
            <ul className="sidebar__list">
              {planner?.gigs.map((g) => (
                <Item
                  key={g.id}
                  icon="gig"
                  label={g.name}
                  active={is("gig", g.id)}
                  onClick={() => onFilter({ kind: "gig", id: g.id })}
                  menu={[
                    { text: "Show Gig", action: () => onFilter({ kind: "gig", id: g.id }) },
                    { text: "Make Gig Crate", enabled: g.setIds.length > 0, action: () => onMakeCrate("gig", g.id) },
                    "-",
                    { text: "Delete Gig…", action: () => onDelete("gig", g.id) },
                  ]}
                />
              ))}
              {planner?.sets.map((st) => {
                const ids = st.chapters.flatMap((c) => c.trackIds);
                return (
                  <Item
                    key={st.id}
                    icon="set"
                    label={st.name}
                    count={ids.length}
                    active={is("set", st.id)}
                    onClick={() => onFilter({ kind: "set", id: st.id })}
                    menu={[
                      { text: "Show Set", action: () => onFilter({ kind: "set", id: st.id }) },
                      { text: "Play Set", enabled: ids.length > 0, action: () => onPlayIds(ids) },
                      { text: "Make Crate on the Stick", enabled: ids.length > 0, action: () => onMakeCrate("set", st.id) },
                      "-",
                      { text: "Delete Set…", action: () => onDelete("set", st.id) },
                    ]}
                  />
                );
              })}
              {planner && planner.sets.length + planner.gigs.length === 0 && <li className="sidebar__empty">Plan a night in chapters, or a gig with its slot.</li>}
            </ul>
            </Section>

            <Section
              {...sec("Playlists")}
              action={<Button variant="plain" icon="plus" onClick={newMenu([{ text: "New Smart Crate", action: () => onNew("crate") }, "-", { text: "Import…", action: onImport }])} title="New smart crate, or import a playlist or library" aria-label="New smart crate or import" />}
            >
            <ul className="sidebar__list">
              {planner?.crates.map((c) => (
                <Item
                  key={c.id}
                  icon="smart"
                  label={c.name}
                  active={is("crate", c.id)}
                  onClick={() => onFilter({ kind: "crate", id: c.id })}
                  menu={[
                    { text: "Show Tracks", action: () => onFilter({ kind: "crate", id: c.id }) },
                    { text: "Make Crate", action: () => onMakeCrate("crate", c.id) },
                    "-",
                    { text: "Delete Smart Crate…", action: () => onDelete("crate", c.id) },
                  ]}
                />
              ))}
              {playlists.map((p) => (
                <Item
                  key={p.id}
                  icon={SOURCE_ICON[p.source] ?? "list"}
                  label={p.name}
                  count={p.trackIds.length}
                  active={is("playlist", p.id)}
                  onClick={() => onFilter({ kind: "playlist", id: p.id })}
                  menu={[
                    { text: "Show Tracks", action: () => onFilter({ kind: "playlist", id: p.id }) },
                    { text: "Play Set", action: () => onPlaySet(p.id) },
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
              {playlists.length === 0 && !planner?.crates.length && <li className="sidebar__empty">Import from Spotify, Deezer, SoundCloud, rekordbox, Traktor or Serato.</li>}
            </ul>
            </Section>
          </>
        )}
      </div>
    </nav>
  );
}
