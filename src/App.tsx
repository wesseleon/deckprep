import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { ask, open, save } from "@tauri-apps/plugin-dialog";
import { revealItemInDir } from "@tauri-apps/plugin-opener";
import { check, type Update } from "@tauri-apps/plugin-updater";
import { relaunch } from "@tauri-apps/plugin-process";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { api, changedFields, DJ_APP_NAME, needOf, type CuePoint, onLibraryChanged, onProgress, onSettingsChanged, onTracksUpdated, type LibraryView, type Progress, type Planner, type Report, type Settings, type SettingsView, type Tags, type TrackItem, type Volume, type SyncPlan } from "./api";
import { duplicates, folderOf, hasProblem, matches, search, type Filter, type GroupBy, type ViewMode } from "./filters";
import { installMacMenu, type MenuActions } from "./menu";
import { ApplyDialog, CrateRules, DropZone, gigSets, gigTrackIds, GigView, hm, hotCues, ImportDialog, Inspector, newCrate, newGig, newSet, Onboarding, ONBOARDED_KEY, PathBar, PlayerBar, SetView, setTrackIds, Sidebar, Stats, Toasts, Toolbar, TrackGrid, TrackTable, UpdateBanner, Welcome, type PlanKind, type UpdateState } from "./components/organisms";
import { player } from "./player";
import { median, qualityIssues } from "./quality";
import { QualityPanel } from "./components/organisms/QualityPanel";
import { cleanUpNames } from "./cleanup";
import { popupMenu, revealLabel } from "./contextMenu";
import { useStatus, n, toast } from "./feedback";
import { listen } from "@tauri-apps/api/event";
import { ProgressBar } from "./components/atoms";
import { migrateHiddenColumns } from "./columns";

const TASK: Record<string, string> = {
  scan: "Reading files",
  analyze: "Analyzing",
  lookup: "Finding info",
  playlist: "Matching playlist",
  ai: "Fixing names",
  cues: "Suggesting hot cues",
  sync: "Syncing sticks",
};

const FILTER_TITLE: Record<string, string> = {
  all: "All Tracks",
  process: "Needs Processing",
  pending: "Changes to Write",
  ready: "Ready",
  problems: "Needs a Look",
  duplicates: "Duplicates",
  favorites: "Favourites",
  samples: "Samples",
  quality: "Quality Check",
  stats: "Stats",
  noGenre: "No Genre",
  noCover: "No Cover",
};

export default function App({ platform = "linux" }: { platform?: string }) {
  const [settings, setSettings] = useState<SettingsView | null>(null);
  const [touring, setTouring] = useState(() => !localStorage.getItem(ONBOARDED_KEY));
  // On macOS the tour is a native sheet; the web view draws it elsewhere, or when the sheet can't open.
  const [webTour, setWebTour] = useState(false);
  const [volumes, setVolumes] = useState<Volume[]>([]);
  const [library, setLibrary] = useState<LibraryView | null>(null);
  const [filter, setFilter] = useState<Filter>({ kind: "all" });
  const [inspectorShown, setInspectorShown] = useState(() => localStorage.getItem("inspector") !== "hidden");
  const toggleInspector = () =>
    setInspectorShown((v) => {
      localStorage.setItem("inspector", v ? "hidden" : "shown");
      return !v;
    });
  // Back and Forward through the places viewed, as in Finder.
  const hist = useRef<{ list: Filter[]; pos: number; moving: boolean }>({ list: [{ kind: "all" }], pos: 0, moving: false });
  useEffect(() => {
    const h = hist.current;
    if (h.moving) {
      h.moving = false;
      return;
    }
    if (JSON.stringify(h.list[h.pos]) === JSON.stringify(filter)) return;
    h.list = [...h.list.slice(0, h.pos + 1), filter].slice(-50);
    h.pos = h.list.length - 1;
  }, [filter]);
  const go = (d: number) => {
    const h = hist.current;
    const to = h.pos + d;
    if (to < 0 || to >= h.list.length) return;
    h.pos = to;
    h.moving = true;
    setFilter(h.list[to]);
  };
  const [query, setQuery] = useState("");
  /** A track to scroll to, asked for by the play bar. */
  const [goTo, setGoTo] = useState<{ id: string; n: number } | undefined>();
  // Finder's views and groups, remembered between launches.
  const [view, setViewState] = useState<ViewMode>(() => (localStorage.getItem("view") === "icons" ? "icons" : "list"));
  const [group, setGroupState] = useState<GroupBy>(() => (localStorage.getItem("group") as GroupBy) || "none");
  const setView = (v: ViewMode) => {
    localStorage.setItem("view", v);
    setViewState(v);
  };
  const setGroup = (g: GroupBy) => {
    localStorage.setItem("group", g);
    setGroupState(g);
  };
  const native = platform === "macos";
  const status = useStatus();
  const [selected, setSelected] = useState<Set<string>>(new Set());
  const [anchor, setAnchor] = useState<string | null>(null);
  const [busy, setBusy] = useState<string | null>(null);
  const [progress, setProgress] = useState<Progress | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [importing, setImporting] = useState(false);
  const [applying, setApplying] = useState<{ running: boolean; report: Report | null; error: string | null } | null>(null);
  const [update, setUpdate] = useState<UpdateState | null>(null);
  const pendingUpdate = useRef<Update | null>(null);
  const [dragging, setDragging] = useState(false);
  /** Tracks that just changed, highlighted for a moment. */
  const [flash, setFlash] = useState<Set<string>>(new Set());
  // Where the sidebar ends, measured, so the native toolbar's Back/Forward start past it (as in Finder).
  const [sidebarEdge, setSidebarEdge] = useState(0);
  useEffect(() => {
    const el = document.querySelector(".sidebar");
    if (!el) return;
    const measure = () => setSidebarEdge(Math.round(el.getBoundingClientRect().right));
    measure();
    const ro = new ResizeObserver(measure);
    ro.observe(el);
    return () => ro.disconnect();
  }, [library]);
  const flashTimer = useRef<number | undefined>(undefined);
  const flashIds = useCallback((ids: string[]) => {
    setFlash(new Set(ids));
    window.clearTimeout(flashTimer.current);
    flashTimer.current = window.setTimeout(() => setFlash(new Set()), 1400);
  }, []);

  useEffect(() => {
    if (!touring) return;
    if (platform !== "macos") return setWebTour(true);
    api.showTour().then((shown) => !shown && setWebTour(true), () => setWebTour(true));
    const un = listen("tour-done", () => {
      localStorage.setItem(ONBOARDED_KEY, "1");
      setTouring(false);
    });
    return () => {
      un.then((f) => f());
    };
  }, [touring, platform]);
  useEffect(() => {
    if (!touring) setWebTour(false);
  }, [touring]);

  // ---- Loading ----
  const refreshVolumes = useCallback(() => api.listVolumes().then(setVolumes).catch(() => {}), []);
  useEffect(() => {
    api.getSettings().then((v) => {
      setSettings(v);
      // Columns once hidden in the header's menu now live in Settings.
      const moved = migrateHiddenColumns();
      if (moved) api.saveSettings({ ...v.settings, columns: moved }).catch(console.error);
    });
    refreshVolumes();
    const t = window.setInterval(refreshVolumes, 4000);
    return () => window.clearInterval(t);
  }, [refreshVolumes]);

  // Theme: follow the system unless the user picked one.
  useEffect(() => {
    const theme = settings?.settings.theme ?? "system";
    if (theme === "system") delete document.documentElement.dataset.theme;
    else document.documentElement.dataset.theme = theme;
  }, [settings?.settings.theme]);
  useEffect(() => {
    document.documentElement.dataset.accent = settings?.settings.accent || "system";
  }, [settings?.settings.accent]);

  // Liquid Glass (macOS 26+), unless turned off in Settings.
  useEffect(() => {
    document.documentElement.dataset.glass = settings?.settings.glass && settings.glassSupported ? "on" : "off";
  }, [settings?.settings.glass, settings?.glassSupported]);

  // Progress events, and tracks that changed in the background.
  useEffect(() => {
    const un = [
      onProgress((p) => setProgress(p)),
      // The Settings window saves; this window follows.
      onSettingsChanged(setSettings),
      onLibraryChanged((lib) => setLibrary((cur) => (cur && cur.root === lib.root ? lib : cur))),
      onTracksUpdated((ts) => {
        flashIds(ts.map((t) => t.id));
        setLibrary((lib) => {
          if (!lib) return lib;
          const by = new Map(ts.map((t) => [t.id, t]));
          return { ...lib, tracks: lib.tracks.map((t) => by.get(t.id) ?? t) };
        });
      }),
    ];
    return () => un.forEach((p) => p.then((f) => f()));
  }, [flashIds]);

  const openLibrary = useCallback(async (path: string) => {
    setBusy(TASK.scan);
    setError(null);
    try {
      let lib = await api.openLibrary(path);
      // Unapplied work from an earlier run (the app quit or crashed before Apply).
      if (lib.restorable) {
        const r = lib.restorable;
        const when = new Date(r.savedAt * 1000).toLocaleString(undefined, { dateStyle: "medium", timeStyle: "short" });
        const what = [r.tracks && n(r.tracks, "track"), r.playlists && n(r.playlists, "playlist")].filter(Boolean).join(" and ");
        const yes = await ask(`Changes to ${what} from ${when} weren’t applied yet. Pick them up, or start from what’s on ${lib.name}?`, {
          title: "Pick up where you left off?",
          kind: "info",
          okLabel: "Pick Up Changes",
          cancelLabel: "Start Fresh",
        });
        lib = yes ? await api.restoreSession() : await api.discardSession();
      }
      setLibrary(lib);
      setSelected(new Set());
      const todo = lib.tracks.filter((t) => needOf(t) === "process").length;
      setFilter({ kind: todo ? "process" : "all" });
      if (lib.tracks.length === 0) toast("info", `No music in ${lib.name}`, { detail: "Deckprep looks for MP3, AAC, ALAC, FLAC, WAV and AIFF files." });
      else if (todo) toast("info", `${lib.name} is open`, { detail: `${n(todo, "track")} of ${lib.tracks.length} need processing.` });
      else toast("success", `${lib.name} is ready`, { detail: `All ${n(lib.tracks.length, "track")} are ready for the players.` });
      api.getSettings().then(setSettings);
    } catch (e) {
      toast("error", "Couldn’t open that", { detail: String(e) });
    } finally {
      setBusy(null);
      setProgress(null);
    }
  }, []);

  const openFolder = useCallback(async () => {
    const dir = await open({ directory: true, title: "Open a USB stick or music folder" });
    if (typeof dir === "string") openLibrary(dir);
  }, [openLibrary]);

  // Drop a folder on the window to open it.
  useEffect(() => {
    const un = getCurrentWebview().onDragDropEvent((e) => {
      const t = e.payload.type;
      setDragging(t === "enter" || t === "over");
      if (t === "drop" && e.payload.paths[0]) openLibrary(e.payload.paths[0]);
    });
    return () => {
      un.then((f) => f());
    };
  }, [openLibrary]);

  // ---- Sets, gigs and smart crates ----
  const [planner, setPlanner] = useState<Planner | null>(null);
  // Sets, gigs and crates changed since the last Apply: something to write even when every track is ready.
  const [planDirty, setPlanDirty] = useState(false);
  useEffect(() => {
    setPlanDirty(false);
    if (!library?.root) return setPlanner(null);
    api.getPlanner().then(setPlanner, () => setPlanner({ sets: [], gigs: [], crates: [] }));
  }, [library?.root]);
  const savePlanner = (p: Planner) => {
    setPlanner(p);
    setPlanDirty(true);
    api.savePlanner(p).catch((e) => toast("error", "Couldn’t save the plan", { detail: String(e) }));
  };
  const planSet = filter.kind === "set" ? planner?.sets.find((x) => x.id === filter.id) : undefined;
  const planGig = filter.kind === "gig" ? planner?.gigs.find((x) => x.id === filter.id) : undefined;
  const planCrate = filter.kind === "crate" ? planner?.crates.find((x) => x.id === filter.id) : undefined;
  const [crateIds, setCrateIds] = useState<string[]>([]);
  const crateKey = planCrate ? JSON.stringify(planCrate) : "";
  useEffect(() => {
    if (!planCrate) return;
    const id = window.setTimeout(() => api.crateTracks(planCrate).then(setCrateIds, () => setCrateIds([])), 120);
    return () => window.clearTimeout(id);
  }, [crateKey, library]);
  /** The tracks a set, gig or crate holds, in its order. */
  const planIds = planSet ? setTrackIds(planSet) : planGig && planner ? gigTrackIds(planGig, planner) : planCrate ? crateIds : null;
  const uniqueName = (base: string, taken: string[]) => {
    if (!taken.includes(base)) return base;
    let i = 2;
    while (taken.includes(`${base} ${i}`)) i++;
    return `${base} ${i}`;
  };
  const newPlan = (kind: PlanKind) => {
    const p = planner ?? { sets: [], gigs: [], crates: [] };
    if (kind === "set") {
      const st = newSet(uniqueName("New Set", p.sets.map((x) => x.name)));
      savePlanner({ ...p, sets: [...p.sets, st] });
      setFilter({ kind: "set", id: st.id });
    } else if (kind === "gig") {
      const g = newGig(uniqueName("New Gig", p.gigs.map((x) => x.name)));
      savePlanner({ ...p, gigs: [...p.gigs, g] });
      setFilter({ kind: "gig", id: g.id });
    } else {
      const c = newCrate(uniqueName("New Smart Crate", p.crates.map((x) => x.name)));
      savePlanner({ ...p, crates: [...p.crates, c] });
      setFilter({ kind: "crate", id: c.id });
    }
  };
  const PLAN_NAME: Record<PlanKind, string> = { set: "set", gig: "gig", crate: "smart crate" };
  const deletePlan = async (kind: PlanKind, id: string) => {
    if (!planner) return;
    const name = (kind === "set" ? planner.sets : kind === "gig" ? planner.gigs : planner.crates).find((x) => x.id === id)?.name ?? "";
    const yes = await ask(kind === "set" ? "Its tracks stay in the library. Gigs that play it no longer will." : "Its tracks stay in the library.", { title: `Delete the ${PLAN_NAME[kind]} “${name}”?`, kind: "warning", okLabel: "Delete", cancelLabel: "Cancel" });
    if (!yes) return;
    savePlanner({
      sets: kind === "set" ? planner.sets.filter((x) => x.id !== id) : planner.sets,
      gigs: kind === "gig" ? planner.gigs.filter((x) => x.id !== id) : planner.gigs.map((g) => (kind === "set" ? { ...g, setIds: g.setIds.filter((x) => x !== id) } : g)),
      crates: kind === "crate" ? planner.crates.filter((x) => x.id !== id) : planner.crates,
    });
    if ("id" in filter && filter.id === id) setFilter({ kind: "all" });
  };
  const makeCrate = async (id: string, name: string, ids: string[]) => {
    if (!ids.length) return toast("info", "Nothing to put in the crate", { detail: "It has no tracks yet." });
    await api.makePlaylist(id, name, ids);
    setLibrary(await api.getLibrary());
    setPlanDirty(true);
    toast("success", `Made the crate “${name}”`, { detail: `${n(ids.length, "track")}, in order. It goes onto the stick with Apply.` });
  };
  const makePlanCrate = (kind: PlanKind, id: string) => {
    if (!planner) return;
    if (kind === "set") {
      const st = planner.sets.find((x) => x.id === id);
      if (st) makeCrate(st.id, st.name, setTrackIds(st));
    } else if (kind === "gig") {
      const g = planner.gigs.find((x) => x.id === id);
      if (g) makeCrate(g.id, g.name, gigTrackIds(g, planner));
    } else {
      const c = planner.crates.find((x) => x.id === id);
      if (c) api.crateTracks(c).then((ids) => makeCrate(c.id, c.name, ids));
    }
  };
  /** Writes a crate for rekordbox, Traktor or Serato, where the person chooses. */
  const exportCrate = (name: string, ids: string[], from?: Element) => {
    const safe = name.replace(/[\\/:*?"<>|]+/g, "-").trim() || "Crate";
    const write = async (format: "rekordbox" | "traktor" | "serato") => {
      let path: string | null = null;
      if (format === "serato") {
        const dir = await open({ directory: true, title: "Choose the drive with your music, or its _Serato_ folder" });
        path = typeof dir === "string" ? dir : null;
      } else {
        const ext = format === "rekordbox" ? "xml" : "nml";
        path = await save({ title: `Export “${name}” for ${format === "rekordbox" ? "rekordbox" : "Traktor"}`, defaultPath: `${safe}.${ext}`, filters: [{ name: format === "rekordbox" ? "rekordbox XML" : "Traktor NML", extensions: [ext] }] });
      }
      if (!path) return;
      try {
        const file = await api.exportCrate(name, ids, format, path);
        const how = format === "rekordbox" ? "In rekordbox: Settings → Advanced → Database → rekordbox xml, choose this file. It shows under rekordbox xml in the tree." : format === "traktor" ? "In Traktor: right-click Playlists → Import Playlist." : "Serato shows it under Crates next time it opens.";
        toast("success", `Exported “${name}”`, { detail: `${file}. ${how}` });
      } catch (e) {
        toast("error", "Couldn’t export the crate", { detail: String(e) });
      }
    };
    popupMenu([
      { text: "rekordbox XML…", action: () => void write("rekordbox") },
      { text: "Traktor NML…", action: () => void write("traktor") },
      { text: "Serato Crate…", action: () => void write("serato") },
    ], from).catch(() => {});
  };

  // ---- Derived ----
  // Quality Check: one kind of problem picked in its panel.
  const [qualityKind, setQualityKind] = useState<string | null>(null);
  useEffect(() => setQualityKind(null), [filter]);
  const visible = useMemo(() => {
    if (!library) return [];
    if (filter.kind === "quality" && qualityKind) return library.tracks.filter((t) => qualityIssues(t).some((i) => i.kind === qualityKind) && search(t, query));
    if (planIds) {
      const byId = new Map(library.tracks.map((t) => [t.id, t]));
      return planIds.map((id) => byId.get(id)).filter((t): t is TrackItem => !!t && search(t, query));
    }
    return library.tracks.filter((t) => matches(t, filter, library) && search(t, query));
  }, [library, filter, query, planIds?.join("|"), qualityKind]);
  const counts = useMemo(() => {
    const ts = library?.tracks ?? [];
    return {
      all: ts.filter((t) => !t.sample).length,
      samples: ts.filter((t) => t.sample).length,
      process: ts.filter((t) => needOf(t) === "process").length,
      pending: ts.filter((t) => needOf(t) === "pending").length,
      ready: ts.filter((t) => needOf(t) === "ready" && !t.skip).length,
      problems: ts.filter(hasProblem).length,
      duplicates: duplicates(ts).size,
      favorites: ts.filter((t) => t.favorite && !t.sample).length,
      quality: ts.filter((t) => qualityIssues(t).length > 0).length,
    };
  }, [library]);
  const loudnessMedian = useMemo(() => median((library?.tracks ?? []).map((t) => t.analysis?.lufs).filter((v): v is number => v != null)), [library]);
  const selectedTracks = useMemo(() => (library ? library.tracks.filter((t) => selected.has(t.id)) : []), [library, selected]);
  /** What the toolbar's actions work on: the selection, or everything shown. */
  const scope = selectedTracks.length > 0 ? selectedTracks : visible;
  const scopeLabel = selectedTracks.length > 0 ? `the ${selectedTracks.length} selected tracks` : `the ${visible.length} tracks shown`;

  const replace = useCallback((ts: TrackItem[]) => {
    const by = new Map(ts.map((t) => [t.id, t]));
    setLibrary((lib) => (lib ? { ...lib, tracks: lib.tracks.map((t) => by.get(t.id) ?? t) } : lib));
  }, []);

  const run = useCallback(async (label: string, f: () => Promise<unknown>, done?: { title: string; detail?: string }) => {
    setBusy(label);
    setError(null);
    try {
      await f();
      if (done) toast("success", done.title, { detail: done.detail });
    } catch (e) {
      toast("error", `${label} didn’t finish`, { detail: String(e) });
    } finally {
      setBusy(null);
      setProgress(null);
    }
  }, []);

  // ---- Linked sticks ----
  const offered = useRef(new Set<string>());
  const mb = (b: number) => (b >= 1e9 ? `${(b / 1e9).toFixed(1)} GB` : `${Math.max(1, Math.round(b / 1e6))} MB`);
  const syncSticks = async (a: Volume, b: Volume) => {
    let plan: SyncPlan;
    try {
      plan = await api.syncPlan(a.path, b.path);
    } catch (e) {
      return toast("error", "Couldn’t compare the sticks", { detail: String(e) });
    }
    const lines: string[] = [];
    if (plan.copy[1]) lines.push(`${n(plan.copy[1], "track")} (${mb(plan.bytes[1])}) go to ${b.name}.`);
    if (plan.copy[0]) lines.push(`${n(plan.copy[0], "track")} (${mb(plan.bytes[0])}) go to ${a.name}.`);
    const removed = plan.remove[0] + plan.remove[1];
    if (removed) lines.push(`${n(removed, "track")} removed from one stick ${removed === 1 ? "is" : "are"} moved to PIONEER/DECKPREP/Removed on the other, not deleted.`);
    if (plan.conflicts.length) lines.push(`${n(plan.conflicts.length, "track")} changed on both: the newer copy wins.`);
    if (!lines.length) lines.push("The music on both sticks already matches.");
    lines.push("Playlists, sets, gigs and crates are merged. Apply on each stick afterwards to update its library for the players.");
    const yes = await ask(lines.join("\n\n"), { title: `Sync ${a.name} and ${b.name}?`, kind: "info", okLabel: "Sync", cancelLabel: "Cancel" });
    if (!yes) return;
    await run(TASK.sync, async () => {
      const r = await api.syncSticks(a.path, b.path);
      const copied = r.copied[0] + r.copied[1];
      const waiting = r.playlists[0] + r.playlists[1];
      const bits = [copied ? `${n(copied, "track")} copied` : "", r.removed[0] + r.removed[1] ? `${n(r.removed[0] + r.removed[1], "track")} moved aside` : "", waiting ? `${n(waiting, "playlist")} to apply` : ""].filter(Boolean);
      if (r.errors.length) toast("error", `${n(r.errors.length, "file")} couldn’t be synced`, { detail: r.errors.slice(0, 3).map(([p, e]) => `${p}: ${e}`).join("\n") });
      else toast("success", `${a.name} and ${b.name} are in sync`, { detail: bits.length ? `${bits.join(", ")}. Apply on each stick to update its library.` : "Nothing needed changing." });
      refreshVolumes();
    });
  };
  const linkSticks = async (a: Volume, b: Volume) => {
    const yes = await ask(`When both are plugged in, Deckprep offers to sync them: music added to either is copied to the other, and playlists, sets and crates are merged.`, { title: `Link ${a.name} with ${b.name}?`, kind: "info", okLabel: "Link", cancelLabel: "Cancel" });
    if (!yes) return;
    try {
      await api.linkSticks(a.path, b.path);
      await refreshVolumes();
      const vs = await api.listVolumes();
      const [va, vb] = [vs.find((v) => v.path === a.path) ?? a, vs.find((v) => v.path === b.path) ?? b];
      offered.current.add(`${va.stickId}|${vb.stickId}`);
      await syncSticks(va, vb);
    } catch (e) {
      toast("error", "Couldn’t link the sticks", { detail: String(e) });
    }
  };
  // Both halves of a link just got plugged in: offer to sync, once per plug-in.
  useEffect(() => {
    for (const l of settings?.settings.links ?? []) {
      const [a, b] = [volumes.find((v) => v.stickId === l.a), volumes.find((v) => v.stickId === l.b)];
      const key = `${l.a}|${l.b}`;
      if (!a || !b) {
        offered.current.delete(key);
        continue;
      }
      if (offered.current.has(key) || busy) continue;
      offered.current.add(key);
      // Opening the app with both in counts too; after a sync in this run it doesn't ask again.
      void syncSticks(a, b);
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [volumes, settings?.settings.links]);

  // ---- Actions ----
  const analyze = () => run(TASK.analyze, () => api.analyze(scope.map((t) => t.id)), { title: `Analyzed ${n(scope.length, "track")}`, detail: "Tempo, beat grid and key are ready to apply." });
  const lookup = () => run(TASK.lookup, () => api.lookup(scope.map((t) => t.id)), { title: `Looked up ${n(scope.length, "track")}`, detail: "Suggestions are shown in orange. Check them before you apply." });
  const ai = () => {
    const prov = settings?.settings.aiProvider ?? "apple";
    const needsKey: Record<string, string> = { claude: "anthropicApiKey", openai: "openaiApiKey", gemini: "geminiApiKey", mistral: "mistralApiKey" };
    if (needsKey[prov] && !settings?.secrets.includes(needsKey[prov] as never)) return void api.openSettings("ai");
    run(TASK.ai, async () => replace(await api.aiNames(scope.map((t) => t.id))), { title: `Cleaned up ${n(scope.length, "name")}` });
  };
  const saveTrack = (t: TrackItem, proposed: Tags, skip: boolean) => api.updateTrack(t.id, proposed, skip).then((t) => replace([t]), (e) => toast("error", "Couldn’t save the change", { detail: String(e) }));
  const bulk = (ids: string[], field: keyof Tags | "skip" | "favorite" | "sample", value: unknown) => api.updateTracks(ids, field, value).then((ts) => {
      replace(ts);
      flashIds(ids);
      toast("success", `Changed ${n(ids.length, "track")}`);
    }, (e) => toast("error", "Couldn’t save the change", { detail: String(e) }));
  // Clean Up Names: genre spellings and "feat." forms, as proposed changes to review.
  const cleanUp = async () => {
    if (!library) return;
    const changes = cleanUpNames(library.tracks);
    if (!changes.length) {
      toast("info", "Names are already tidy", { detail: "No genre spellings or featured-artist forms to even out." });
      return;
    }
    const groups = new Map<string, { field: "genre" | "artist" | "title"; to: string; ids: string[] }>();
    for (const c of changes) {
      const k = `${c.field}\u0001${c.to}`;
      const g = groups.get(k) ?? { field: c.field, to: c.to, ids: [] };
      g.ids.push(c.id);
      groups.set(k, g);
    }
    try {
      for (const g of groups.values()) replace(await api.updateTracks(g.ids, g.field, g.to));
      const ids = [...new Set(changes.map((c) => c.id))];
      flashIds(ids);
      toast("success", `Tidied names on ${n(ids.length, "track")}`, { detail: "Shown in orange in Changes to Write. Nothing is written until you apply." });
    } catch (e) {
      toast("error", "Couldn’t tidy the names", { detail: String(e) });
    }
  };
  const revert = (id: string) => api.revertTrack(id).then((t) => {
      replace([t]);
      toast("info", "Changes undone", { detail: t.current.title ?? undefined });
    });
  const applyCandidate = (id: string, index: number, withArt: boolean) => run("Applying match", async () => {
      replace([await api.applyCandidate(id, index, withArt)]);
      flashIds([id]);
    });
  const chooseArt = async (id: string) => {
    const f = await open({ title: "Choose a cover", filters: [{ name: "Images", extensions: ["jpg", "jpeg", "png", "webp"] }] });
    if (typeof f === "string") run("Loading cover", async () => replace([await api.setArtwork(id, f)]));
  };
  const artUrl = (id: string, url: string) => run("Loading cover", async () => replace([await api.setArtwork(id, url)]));
  const soundcloudTrack = (id: string, url: string) => run("Looking up SoundCloud", async () => replace([await api.lookupSoundcloudTrack(id, url)]));
  const artData = (id: string, bytes: Uint8Array) => run("Loading cover", async () => replace([await api.setArtworkData(id, bytes)]));
  const setCues = (id: string, cues: CuePoint[]) => api.setCues(id, cues).then((t) => replace([t]), (e) => toast("error", "Couldn’t save the hot cue", { detail: String(e) }));
  const suggestCues = (id: string) =>
    api.suggestCues(id).then(
      (t) => {
        replace([t]);
        const n = t.cues.filter((c) => c.slot > 0).length;
        toast("success", n === 1 ? "1 hot cue suggested" : `${n} hot cues suggested`, { detail: "Check them with Quick Check. Revert undoes them." });
      },
      (e) => toast("error", "Couldn’t suggest hot cues", { detail: String(e) }),
    );
  const clearArt = (id: string) => api.clearArtwork(id).then((t) => replace([t]));
  const reveal = (path: string) => revealItemInDir(path).catch((e) => toast("error", "Couldn’t show the file", { detail: String(e) }));


  const importPlaylist = async (url: string) => {
    const pl = await api.importPlaylist(url);
    setLibrary(await api.getLibrary());
    setFilter({ kind: "playlist", id: pl.id });
    toast("success", `Imported “${pl.name}”`, { detail: pl.missing.length ? `${n(pl.trackIds.length, "track")} matched, ${pl.missing.length} not on this stick.` : `All ${n(pl.trackIds.length, "track")} matched.` });
    return pl;
  };
  const importLibrary = async (path: string) => {
    const s = await api.importLibrary(path);
    setLibrary(await api.getLibrary());
    if (s.matched) toast("success", `Imported from ${DJ_APP_NAME[s.app]}`, { detail: `${n(s.matched, "track")} matched. Check the changes, then Apply.` });
    return s;
  };
  // Hot cues from the keyboard, as on the players: 1–8 jumps to A–H of the loaded track, Shift sets it at the playhead.
  const libraryRef = useRef(library);
  libraryRef.current = library;
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.metaKey || e.ctrlKey || e.altKey || (e.target as HTMLElement).closest("input, textarea, select, [contenteditable]")) return;
      const m = e.code.match(/^Digit([1-8])$/);
      const id = player.loadedId();
      const t = id && libraryRef.current?.tracks.find((x) => x.id === id);
      if (!m || !t) return;
      e.preventDefault();
      const slot = Number(m[1]);
      if (e.shiftKey) {
        const next = hotCues.set(t, slot);
        if (next) setCues(t.id, next);
      } else hotCues.jump(t, slot);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  /** The right-click menu of a track: for the selection when the track is in it, else for that track alone. */
  const trackMenu = (t: TrackItem) => {
    if (!library) return;
    const ids = selected.has(t.id) ? [...selected] : [t.id];
    const list = library.tracks.filter((x) => ids.includes(x.id));
    const many = list.length > 1 ? ` ${list.length} Tracks` : "";
    const skipped = list.every((x) => x.skip);
    const samples = list.every((x) => x.sample);
    popupMenu([
      { text: "Play", action: () => player.play(t) },
      { text: revealLabel(platform), action: () => reveal(t.path) },
      "-",
      { text: `Analyze${many}`, action: () => run(TASK.analyze, () => api.analyze(ids), { title: `Analyzed ${n(ids.length, "track")}`, detail: "Tempo, beat grid and key are ready to apply." }) },
      { text: `Find Info${many}`, action: () => run(TASK.lookup, () => api.lookup(ids), { title: `Looked up ${n(ids.length, "track")}`, detail: "Suggestions are shown in orange. Check them before you apply." }) },
      ...(list.length === 1 ? [{ text: "Choose Cover…", action: () => chooseArt(t.id) }] : []),
      { text: `Suggest Hot Cues${many}`, action: () => suggestCuesFor(ids) },
      "-",
      { text: "Revert to Tags in File", enabled: list.some((x) => changedFields(x).length > 0 || !!x.proposedArt), action: () => list.forEach((x) => revert(x.id)) },
      { text: "Favourite", checked: list.every((x) => x.favorite), action: () => bulk(ids, "favorite", !list.every((x) => x.favorite)) },
      { text: "Leave Out When Applying", checked: skipped, action: () => bulk(ids, "skip", !skipped) },
      { text: "Sample", checked: samples, action: () => bulk(ids, "sample", !samples) },
      "-",
      { text: list.length > 1 ? "Copy File Paths" : "Copy File Path", action: () => navigator.clipboard.writeText(list.map((x) => x.path).join("\n")) },
      "-",
      { text: platform === "windows" ? `Delete${many}…` : `Move${many || ""} to Trash…`, action: () => trash(list) },
      ...(planner?.sets.length && settings?.settings.planner !== false ? (["-"] as const) : []),
      ...(settings?.settings.planner !== false ? (planner?.sets ?? []) : []).map((st) => ({
        text: `Add to “${st.name}”`,
        action: () => {
          const have = new Set(setTrackIds(st));
          const add = ids.filter((i) => !have.has(i));
          const chapters = st.chapters.map((c, i) => (i === st.chapters.length - 1 ? { ...c, trackIds: [...c.trackIds, ...add] } : c));
          savePlanner({ ...planner!, sets: planner!.sets.map((x) => (x.id === st.id ? { ...st, chapters } : x)) });
          toast("success", `Added ${n(add.length, "track")} to “${st.name}”`, { detail: add.length < ids.length ? "Tracks already in the set stay where they are." : undefined });
        },
      })),
    ]).catch(() => {});
  };
  /** Hot cues for many tracks at once; tracks with hot cues of their own can keep them. */
  const suggestCuesFor = async (ids: string[]) => {
    const have = library?.tracks.filter((x) => ids.includes(x.id) && x.cues.some((c) => c.slot > 0)).length ?? 0;
    let again = false;
    if (have > 0) {
      again = await ask(`${n(have, "track")} of ${ids.length} already ${have === 1 ? "has" : "have"} hot cues. Replace those too? Memory cues always stay.`, {
        title: "Suggest hot cues",
        kind: "info",
        okLabel: "Replace",
        cancelLabel: "Keep Theirs",
      });
    }
    await run(TASK.cues, async () => {
      const r = await api.suggestCuesMany(ids, again);
      replace(r.tracks);
      flashIds(r.tracks.map((x) => x.id));
      const failed = r.skipped.filter(([, why]) => !why.startsWith("Has hot cues"));
      toast(r.tracks.length ? "success" : "info", `Hot cues for ${n(r.tracks.length, "track")}`, {
        detail: failed.length ? `${n(failed.length, "track")} left as ${failed.length === 1 ? "it was" : "they were"}: ${failed[0][1]}` : "Check them in the inspector before you apply.",
      });
    });
  };
  /** Moves files to the Trash (the Recycle Bin on Windows), after asking. */
  const trash = async (list: TrackItem[]) => {
    const one = list.length === 1;
    const bin = platform === "windows" ? "the Recycle Bin" : "the Trash";
    const yes = await ask(`${one ? `“${list[0].fileName}”` : n(list.length, "file")} will be moved to ${bin}. You can put ${one ? "it" : "them"} back from there.`, {
      title: one ? `Move “${list[0].proposed.title || list[0].fileName}” to ${bin}?` : `Move ${list.length} files to ${bin}?`,
      kind: "warning",
      okLabel: platform === "windows" ? "Delete" : "Move to Trash",
      cancelLabel: "Cancel",
    });
    if (!yes) return;
    try {
      setLibrary(await api.trashTracks(list.map((x) => x.id)));
      setSelected(new Set());
      toast("info", `Moved ${n(list.length, "file")} to ${bin}`);
    } catch (e) {
      setLibrary(await api.getLibrary());
      toast("error", "Some files weren’t moved", { detail: String(e) });
    }
  };
  const removePlaylist = async (id: string) => {
    const name = library?.playlists.find((p) => p.id === id)?.name;
    await api.removePlaylist(id);
    toast("info", `Removed “${name ?? "playlist"}”`);
    setLibrary(await api.getLibrary());
    if (filter.kind === "playlist" && filter.id === id) setFilter({ kind: "all" });
  };

  const apply = async () => {
    setApplying({ running: true, report: null, error: null });
    try {
      const report = await api.applyChanges();
      setLibrary(await api.getLibrary());
      setApplying({ running: false, report, error: null });
      if (!report.errors.length) setPlanDirty(false);
      if (report.errors.length) toast("error", `Done, with ${n(report.errors.length, "problem")}`, { detail: "See the list in the Apply window." });
      else toast("success", "The stick is ready", { detail: `${report.tracks ? `${n(report.tracks, "track")} prepared` : "Sets, gigs and crates saved"}. Eject it before you pull it out.` });
    } catch (e) {
      setApplying({ running: false, report: null, error: String(e) });
    } finally {
      setProgress(null);
    }
  };

  // ---- Updates ----
  const checkUpdates = useCallback(async (quiet: boolean) => {
    try {
      const u = await check();
      if (u) {
        pendingUpdate.current = u;
        setUpdate({ version: u.version, notes: u.body, downloading: false, done: 0, total: 0 });
      } else if (!quiet) {
        setUpdate(null);
        toast("success", "You’re up to date", { detail: `Deckprep ${settings?.version ?? ""} is the latest version.` });
      }
    } catch (e) {
      if (quiet) return;
      const msg = String(e);
      // No release published yet: nothing newer exists, so this isn't a failure.
      if (/valid release JSON|404|Not Found/i.test(msg)) {
        toast("success", "You’re up to date", { detail: `No newer version of Deckprep is published yet.` });
      } else if (/network|connect|dns|timed? ?out|offline/i.test(msg)) {
        toast("error", "Couldn’t check for updates", { detail: "Deckprep couldn’t reach GitHub. Check your connection and try again." });
      } else {
        toast("error", "Couldn’t check for updates", { detail: msg });
      }
    }
  }, [settings?.version]);
  useEffect(() => {
    const un = listen("check-updates", () => checkUpdates(false));
    return () => {
      un.then((f) => f());
    };
  }, [checkUpdates]);
  const settingsLoaded = settings !== null;
  const autoCheck = settings?.settings.checkUpdates ?? false;
  useEffect(() => {
    if (settingsLoaded && autoCheck) checkUpdates(true);
    // Once, when the settings first arrive.
  }, [settingsLoaded]); // eslint-disable-line react-hooks/exhaustive-deps
  const installUpdate = async () => {
    const u = pendingUpdate.current;
    if (!u) return;
    setUpdate((s) => (s ? { ...s, downloading: true } : s));
    try {
      await u.downloadAndInstall((ev) => {
        if (ev.event === "Started") setUpdate((s) => (s ? { ...s, total: ev.data.contentLength ?? 0 } : s));
        if (ev.event === "Progress") setUpdate((s) => (s ? { ...s, done: s.done + ev.data.chunkLength } : s));
      });
      await relaunch();
    } catch (e) {
      setUpdate((s) => (s ? { ...s, error: String(e) } : s));
    }
  };

  // ---- macOS menu (actions read the latest state through a ref) ----
  const actions = useRef<MenuActions | null>(null);
  actions.current = {
    settings: () => api.openSettings(),
    openFolder,
    importPlaylist: () => library && setImporting(true),
    apply: () => library && setApplying({ running: false, report: null, error: null }),
    analyze: () => library && analyze(),
    lookup: () => library && lookup(),
    checkUpdates: () => checkUpdates(false),
    help: (topic?: string) => api.openHelp(topic),
    tour: () => setTouring(true),
    view: (v) => setView(v),
    inspector: () => library && toggleInspector(),
    find: () => library && (native ? api.nativeToolbar({ focusSearch: true }) : document.querySelector<HTMLInputElement>(".toolbar input[type=search]")?.focus()),
    back: () => go(-1),
    forward: () => go(1),
    show: (kind) => library && setFilter({ kind }),
  };
  useEffect(() => {
    if (platform !== "macos") return;
    const call = (k: Exclude<keyof MenuActions, "help" | "view" | "show">) => () => actions.current?.[k]();
    installMacMenu({
      settings: call("settings"),
      openFolder: call("openFolder"),
      importPlaylist: call("importPlaylist"),
      apply: call("apply"),
      analyze: call("analyze"),
      lookup: call("lookup"),
      checkUpdates: call("checkUpdates"),
      help: (topic?: string) => actions.current?.help(topic),
      tour: call("tour"),
      view: (v) => actions.current?.view(v),
      find: call("find"),
      inspector: call("inspector"),
      back: call("back"),
      forward: call("forward"),
      show: (kind) => actions.current?.show(kind),
    }).catch(console.error);
  }, [platform]);
  // Ctrl+, and Ctrl+O on Windows and Linux.
  useEffect(() => {
    if (platform === "macos") return;
    const onKey = (e: KeyboardEvent) => {
      if (e.ctrlKey && e.key === ",") api.openSettings();
      if (e.key === "F1") api.openHelp();
      if (e.ctrlKey && e.key === "o") {
        e.preventDefault();
        openFolder();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [platform, openFolder]);

  const playlist = filter.kind === "playlist" ? library?.playlists.find((p) => p.id === filter.id) : undefined;
  const title = playlist?.name ?? planSet?.name ?? planGig?.name ?? planCrate?.name ?? (filter.kind === "folder" ? filter.path.split("/").pop() : FILTER_TITLE[filter.kind]) ?? "";
  const subtitle = !library
    ? ""
    : planSet
      ? `Set · ${n(visible.length, "track")} · ${hm(planSet.chapters.reduce((m, c) => m + c.minutes, 0))} planned`
      : planGig
        ? ["Gig", planGig.venue, planGig.date && new Date(`${planGig.date}T12:00`).toLocaleDateString(undefined, { day: "numeric", month: "short", year: "numeric" })].filter(Boolean).join(" · ")
        : planCrate
          ? `Smart crate · ${n(visible.length, "track")}`
          : `${library.name} · ${visible.length} tracks${counts.process ? ` · ${counts.process} need processing` : ""}`;
  // ---- macOS: the native toolbar shows this window's state and sends its clicks here ----
  const toolbarActions = useRef<Record<string, (v?: string) => void>>({});
  toolbarActions.current = {
    analyze,
    lookup,
    ai,
    settings: () => api.openSettings(),
    apply: () => setApplying({ running: false, report: null, error: null }),
    view: (v) => v && setView(v as ViewMode),
    group: (g) => g && setGroup(g as GroupBy),
    search: (q) => setQuery(q ?? ""),
    inspector: toggleInspector,
    back: () => go(-1),
    forward: () => go(1),
  };
  // The native toolbar's height (it changes with Icon and Text), so the web content starts below it.
  useEffect(() => {
    if (!native) return;
    const un = listen<{ toolbarHeight: number; sizeMode: number }>("chrome", (e) => {
      document.documentElement.style.setProperty("--native-toolbar-height", `${e.payload.toolbarHeight}px`);
      // The system's sidebar size (small, medium, large), which Finder's sidebar and lists follow.
      document.documentElement.dataset.size = ["small", "medium", "large"][e.payload.sizeMode - 1] ?? "medium";
    });
    return () => {
      un.then((f) => f());
    };
  }, [native]);
  useEffect(() => {
    if (!native) return;
    const un = listen<{ id: string; value?: string }>("toolbar", (e) => toolbarActions.current[e.payload.id]?.(e.payload.value));
    return () => {
      un.then((f) => f());
    };
  }, [native]);
  const applyCountNow = library ? library.tracks.filter((t) => !t.skip && needOf(t) !== "ready").length : 0;
  useEffect(() => {
    if (!native) return;
    const canAct = !!library && scope.length > 0 && !busy;
    api
      .nativeToolbar({
        visible: !!library,
        canBack: hist.current.pos > 0,
        canForward: hist.current.pos < hist.current.list.length - 1,
        sidebarWidth: sidebarEdge || parseFloat(getComputedStyle(document.documentElement).getPropertyValue("--sidebar-width")) || 220,
        title,
        subtitle: busy ?? status ?? subtitle,
        canAct,
        tips: [`Detect BPM, key and beat grid for ${scopeLabel}`, `Find details and covers for ${scopeLabel}`, `Let the AI clean up messy names for ${scopeLabel}`],
        view,
        group,
        query,
        applyTitle: applyCountNow > 0 ? `Apply ${applyCountNow}` : planDirty ? "Apply" : "Up to Date",
        applyEnabled: canAct && (applyCountNow > 0 || planDirty),
      })
      .catch(() => {});
  }, [native, library, scope.length, scopeLabel, busy, view, group, query, applyCountNow, planDirty, title, subtitle, status, filter, sidebarEdge]);
  // Stop playing when the stick closes.
  useEffect(() => {
    if (!library) player.stop();
  }, [library]);

  // Sets, gigs and smart crates turned off in Settings: leave one that's open.
  useEffect(() => {
    if (settings?.settings.planner === false && ["set", "gig", "crate"].includes(filter.kind)) setFilter({ kind: "all" });
  }, [settings?.settings.planner, filter.kind]);

  // ---- Render ----
  const s = settings?.settings;
  /** Saves one setting; the new settings come back through settings-changed. */
  const setSetting = <K extends keyof Settings>(k: K, v: Settings[K]) => {
    if (!s) return;
    setSettings((old) => old && { ...old, settings: { ...old.settings, [k]: v } });
    api.saveSettings({ ...s, [k]: v }).catch(console.error);
  };
  const applyCount = library ? library.tracks.filter((t) => !t.skip && needOf(t) !== "ready").length : 0;
  const busyLabel = busy && progress && progress.total > 1 && progress.done < progress.total ? `${busy} ${progress.done} of ${progress.total}` : busy;

  return (
    <div className={library ? "app" : "app app--welcome"}>
      {!library ? (
        <Welcome platform={platform} volumes={volumes} recent={s?.recent ?? []} busy={!!busy} error={error} onOpen={openLibrary} onOpenFolder={openFolder} onTour={() => setTouring(true)} />
      ) : (
        <>
          <Sidebar
            volumes={volumes}
            library={library}
            filter={filter}
            counts={counts}
            onFilter={(f) => {
              setFilter(f);
              setSelected(new Set());
            }}
            onOpen={openLibrary}
            onOpenFolder={openFolder}
            onImport={() => setImporting(true)}
            onRemovePlaylist={removePlaylist}
            planner={planner}
            plannerOn={s?.planner !== false}
            links={s?.links}
            onLink={linkSticks}
            onSync={syncSticks}
            onUnlink={async (id) => {
              await api.unlinkSticks(id).catch((e) => toast("error", "Couldn’t unlink", { detail: String(e) }));
              refreshVolumes();
            }}
            onNew={newPlan}
            onDelete={deletePlan}
            onMakeCrate={makePlanCrate}
            onPlayIds={(ids) => {
              const byId = new Map(library.tracks.map((t) => [t.id, t]));
              player.playSet(ids.map((i) => byId.get(i)).filter((t): t is TrackItem => !!t));
            }}
            onPlaySet={(id) => {
              const pl = library.playlists.find((p) => p.id === id);
              const byId = new Map(library.tracks.map((t) => [t.id, t]));
              const list = (pl?.trackIds ?? []).map((i) => byId.get(i)).filter((t): t is TrackItem => !!t);
              if (!list.length) return toast("info", "Nothing to play", { detail: "None of this playlist’s tracks are open here." });
              setFilter({ kind: "playlist", id });
              player.playSet(list);
            }}
          />
          <main className="main">
            {update && <UpdateBanner u={update} onInstall={installUpdate} onDismiss={() => setUpdate(null)} />}
            <Toolbar
              native={native}
              view={view}
              onView={setView}
              group={group}
              onGroup={setGroup}
              title={title}
              subtitle={subtitle}
              query={query}
              onQuery={setQuery}
              busy={busyLabel}
              scope={scopeLabel}
              applyCount={applyCount}
              planDirty={planDirty}
              canAct={scope.length > 0}
              onAnalyze={analyze}
              onLookup={lookup}
              onAi={ai}
              onSettings={() => api.openSettings()}
              onApply={() => setApplying({ running: false, report: null, error: null })}
            />
            <div className={inspectorShown ? "workspace" : "workspace workspace--wide"}>
              <div className="workspace__list">
              {(() => {
                const props = {
                  tracks: visible,
                  selected,
                  anchor,
                  group: filter.kind === "duplicates" ? ("duplicate" as const) : group,
                  notation: s?.keyNotation ?? "camelot",
                  empty: query ? "No tracks match your search." : filter.kind === "process" ? "Nothing left to process." : filter.kind === "duplicates" ? "No duplicates found." : "No tracks here.",
                  onSelect: (ids: Set<string>, a?: string) => {
                    setSelected(ids);
                    if (a !== undefined) setAnchor(a);
                  },
                  onMenu: trackMenu,
                  onFavorite: (t: TrackItem) => bulk(selected.has(t.id) ? [...selected] : [t.id], "favorite", !t.favorite),
                  columns: s?.columns,
                  reveal: goTo,
                  onColumns: (c: string[]) => setSetting("columns", c),
                };
                if (planSet && library && planner)
                  return (
                    <SetView
                      set={planSet}
                      library={library}
                      notation={s?.keyNotation ?? "camelot"}
                      start={planner.gigs.find((g) => gigSets(g, planner)[0]?.id === planSet.id)?.start}
                      selected={selected}
                      onSelect={(ids) => setSelected(ids)}
                      onChange={(st) => savePlanner({ ...planner, sets: planner.sets.map((x) => (x.id === st.id ? st : x)) })}
                      onMakeCrate={(st) => makeCrate(st.id, st.name, setTrackIds(st))}
                      onExport={exportCrate}
                    />
                  );
                if (planGig && library && planner)
                  return (
                    <GigView
                      gig={planGig}
                      planner={planner}
                      library={library}
                      onChange={(g) => savePlanner({ ...planner, gigs: planner.gigs.map((x) => (x.id === g.id ? g : x)) })}
                      onOpenSet={(id) => setFilter({ kind: "set", id })}
                      onNewSet={() => newPlan("set")}
                      onMakeCrate={(g) => makePlanCrate("gig", g.id)}
                      onExport={exportCrate}
                    />
                  );
                if (planCrate && library && planner) {
                  const table = view === "icons" ? <TrackGrid {...props} empty="No tracks match these rules." /> : <TrackTable {...props} flash={flash} empty="No tracks match these rules." />;
                  return (
                    <div className="crate-view">
                      <CrateRules
                        crate={planCrate}
                        library={library}
                        notation={s?.keyNotation ?? "camelot"}
                        count={crateIds.length}
                        onChange={(c) => savePlanner({ ...planner, crates: planner.crates.map((x) => (x.id === c.id ? c : x)) })}
                        onMakeCrate={() => makeCrate(planCrate.id, planCrate.name, crateIds)}
                        onExport={(from) => exportCrate(planCrate.name, crateIds, from)}
                      />
                      {table}
                    </div>
                  );
                }
                if (filter.kind === "stats" && library)
                  return (
                    <Stats
                      tracks={library.tracks}
                      notation={s?.keyNotation ?? "camelot"}
                      onFilter={setFilter}
                      onCleanUp={cleanUp}
                      onCheckAudio={(ids) => run(TASK.analyze, () => api.analyze(ids), { title: `Checked ${n(ids.length, "track")}`, detail: "Loudness, energy and quality are measured. Tempo and key you set stay as they are." })}
                    />
                  );
                if (filter.kind === "quality" && library)
                  return (
                    <div className="crate-view">
                      <QualityPanel
                        tracks={library.tracks.filter((t) => !t.sample)}
                        kind={qualityKind}
                        onKind={setQualityKind}
                        busy={!!busy}
                        onCheck={(ids) => run(TASK.analyze, () => api.analyze(ids), { title: `Checked ${n(ids.length, "track")}`, detail: "Loudness, energy and quality are measured." })}
                      />
                      {view === "icons" ? <TrackGrid {...props} /> : <TrackTable {...props} flash={flash} />}
                    </div>
                  );
                if (view === "icons") return <TrackGrid {...props} />;
                return <TrackTable {...props} flash={flash} />;
              })()}
              <PlayerBar
                queue={visible}
                onShow={(t) => {
                  // Not in this view: the list that holds every track (or every sample).
                  if (!visible.some((v) => v.id === t.id)) {
                    setQuery("");
                    setFilter({ kind: t.sample ? "samples" : "all" });
                  }
                  setSelected(new Set([t.id]));
                  setAnchor(t.id);
                  setGoTo((r) => ({ id: t.id, n: (r?.n ?? 0) + 1 }));
                }}
              />
              {native && library && (
                <PathBar
                  root={library.name}
                  path={selectedTracks.length === 1 ? `${folderOf(selectedTracks[0])}/${selectedTracks[0].fileName}` : filter.kind === "folder" ? filter.path : ""}
                  onFolder={(path) => setFilter({ kind: "folder", path })}
                  status={
                    progress && busy ? (
                      <>
                        <span className="cell__text">{busyLabel}</span>
                        <ProgressBar value={progress.done} max={progress.total} />
                      </>
                    ) : undefined
                  }
                  onCopy={() => {
                    const t = selectedTracks[0];
                    if (t) navigator.clipboard.writeText(t.path).then(() => toast("success", "Path copied", { detail: t.path }), (e) => toast("error", "Couldn’t copy the path", { detail: String(e) }));
                  }}
                />
              )}
              </div>
              <div className="workspace__side">
              <Inspector
                shown={inspectorShown}
                native={native}
                covered={dragging || importing || !!applying || (touring && !webTour)}
                tracks={selectedTracks}
                hidden={s?.inspectorHidden}
                notation={s?.keyNotation ?? "camelot"}
                busy={!!busy}
                onSave={saveTrack}
                onBulk={bulk}
                onRevert={revert}
                onCandidate={applyCandidate}
                onChooseArt={chooseArt}
                onArtData={artData}
                onArtUrl={artUrl}
                onSoundcloud={soundcloudTrack}
                onClearArt={clearArt}
                onReveal={reveal}
                onCues={setCues}
                onSuggestCues={suggestCues}
                onFavorite={(ids, on) => bulk(ids, "favorite", on)}
                onCheck={(ids) => run(TASK.analyze, () => api.analyze(ids), { title: `Checked ${n(ids.length, "track")}`, detail: "Loudness, energy and quality are measured." })}
                loudnessMedian={loudnessMedian}
              />
              </div>
            </div>
            {progress && busy && !(native && library) && (
              <footer className="statusbar" role="status">
                <span className="cell__text">{progress.current || busyLabel}</span>
                <ProgressBar value={progress.done} max={progress.total} />
              </footer>
            )}
          </main>
        </>
      )}

      {touring && webTour && <Onboarding view={settings} platform={platform} onDone={() => setTouring(false)} />}
      <Toasts />
      {dragging && <DropZone />}
      {importing && <ImportDialog native={native} onImport={importPlaylist} onImportLibrary={importLibrary} onClose={() => setImporting(false)} />}
      {applying && library && s && (
        <ApplyDialog
          library={library}
          planner={planner}
          settings={s}
          platform={platform}
          native={native}
          progress={progress}
          report={applying.report}
          error={applying.error}
          running={applying.running}
          onApply={apply}
          onClose={() => setApplying(null)}
          onReveal={reveal}
        />
      )}
    </div>
  );
}
