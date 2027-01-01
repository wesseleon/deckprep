// What the Apply window shows, worked out once: the web dialog (Windows, Linux) draws it,
// and on macOS the native sheet (Apply.swift) gets it as JSON and draws the same.
import { needOf, type LibraryView, type Planner, type Progress, type Report, type Settings } from "./api";
import type { IconName } from "./components/atoms";

export interface ApplyTile {
  /** The web icon and its SF Symbol on macOS. */
  icon: IconName;
  symbol: string;
  value: string;
  label: string;
  tone?: "orange" | "red" | "green";
}

export interface ApplyStep {
  label: string;
  state: "done" | "now" | "next";
}

export interface ApplyViewModel {
  phase: "review" | "running" | "done";
  title: string;
  /** Where it writes: the stick's name and path. */
  where: { verb: string; name: string; path: string };
  tiles: ApplyTile[];
  notices: { tone: "orange" | "blue" | "red" | "neutral"; text: string }[];
  error: string | null;
  run: { fraction: number; percent: string; stage: string; detail: string; eta: string; steps: ApplyStep[] } | null;
  report: { ok: boolean; line: string; errors: { id: string; text: string }[]; notes: { id: string; text: string }[]; destination: string } | null;
  revealLabel: string;
  /** Nothing to write: Apply stays off. */
  empty: boolean;
}

const n = (count: number, one: string, many = `${one}s`) => `${count} ${count === 1 ? one : many}`;

/** How long is left, as people say it: "About 2 minutes left". */
export function etaText(seconds: number): string {
  if (!isFinite(seconds) || seconds <= 0) return "";
  if (seconds < 10) return "Almost done";
  if (seconds < 60) return "Less than a minute left";
  const m = Math.round(seconds / 60);
  return m === 1 ? "About a minute left" : `About ${m} minutes left`;
}

/** Share of the whole job: preparing tracks is most of it, writing the libraries the rest. */
function fraction(p: Progress | null, engine: boolean): number {
  if (!p) return 0;
  const part = p.total > 0 ? Math.min(1, p.done / p.total) : 0;
  const lib = engine ? 0.08 : 0.12;
  switch (p.task) {
    case "export-tracks":
      return part * (1 - lib - (engine ? 0.06 : 0));
    case "export-library":
      return 1 - lib - (engine ? 0.06 : 0) + part * lib;
    case "export-engine":
      return 0.94 + part * 0.06;
    case "export-done":
      return 1;
    default:
      return 0;
  }
}

export function applyView(a: {
  library: LibraryView;
  planner?: Planner | null;
  settings: Settings;
  progress: Progress | null;
  report: Report | null;
  error: string | null;
  running: boolean;
  /** When this run started (ms), for the time left. */
  startedAt: number | null;
  now: number;
  platform: string;
}): ApplyViewModel {
  const { library, planner, settings, progress, report, running } = a;
  const live = library.tracks.filter((t) => !t.skip);
  const count = (f: (t: (typeof live)[number]) => boolean) => live.filter(f).length;
  const process = count((t) => needOf(t) === "process");
  const pending = count((t) => needOf(t) === "pending");
  const covers = count((t) => !!t.proposedArt);
  const conversions = count((t) => !!t.convertTo);
  const renames = count((t) => !!t.fixExtension && !t.convertTo);
  const skipped = library.tracks.length - live.length;
  const madeHere = library.playlists.filter((p) => p.source !== "folder" && p.source !== "stick");
  const crates = (planner?.crates ?? []).filter((c) => !library.playlists.some((p) => p.name === c.name));
  const playlists = madeHere.length + crates.length;
  const inPlace = !settings.destination;
  const path = settings.destination ?? library.root ?? "";
  const name = inPlace ? library.name || path.split("/").pop() || path : path.split(/[\\/]/).pop() || path;
  const revealLabel = a.platform === "macos" ? "Show in Finder" : a.platform === "windows" ? "Show in Explorer" : "Show in Files";
  const engine = settings.engineLibrary;

  const tiles: ApplyTile[] = [];
  const tile = (value: number, icon: IconName, symbol: string, label: string, tone?: ApplyTile["tone"]) => value > 0 && tiles.push({ icon, symbol, value: String(value), label, tone });

  if (report) {
    tile(report.tracks, "music", "music.note", "tracks in the library");
    tile(report.playlists, "list", "music.note.list", report.playlists === 1 ? "playlist" : "playlists");
    tile(report.analysed, "wave", "waveform", "analysed");
    tile(report.tagsWritten, "tag", "tag", "tagged");
    tile(report.converted, "convert", "arrow.triangle.2.circlepath", "converted");
    tile(report.copied, "doc", "doc.on.doc", "copied");
    if (report.engineTracks != null) tile(report.engineTracks, "drive", "externaldrive", "in Engine DJ");
    tile(report.errors.length, "alert", "exclamationmark.triangle", report.errors.length === 1 ? "problem" : "problems", "red");
    const ok = report.errors.length === 0;
    return {
      phase: "done",
      title: ok ? "All Set" : "Applied, with Problems",
      where: { verb: inPlace ? "Written to" : "Saved to", name, path: report.destination },
      tiles,
      notices: report.backup ? [{ tone: "neutral", text: "The previous library is backed up in PIONEER/DECKPREP." }] : [],
      error: null,
      run: null,
      report: {
        ok,
        line: ok ? "Eject the stick before you unplug it." : "The files listed weren’t changed; everything else is on the stick. Eject it before you unplug it.",
        errors: report.errors.map(([id, text]) => ({ id, text })),
        notes: (report.notes ?? []).map(([id, text]) => ({ id, text })),
        destination: report.destination,
      },
      revealLabel,
      empty: false,
    };
  }

  tile(process, "wave", "waveform", "get waveforms, beat grids and BPM");
  tile(pending, "edit", "pencil", "get new details");
  tile(covers, "image", "photo", covers === 1 ? "new cover" : "new covers");
  tile(conversions, "convert", "arrow.triangle.2.circlepath", `become ${settings.output.format.toUpperCase()}`);
  tile(renames, "doc", "doc.badge.gearshape", "renamed to their real type");
  tile(playlists, "list", "music.note.list", playlists === 1 ? "playlist from crates and imports" : "playlists from crates and imports");
  tile(skipped, "skip", "minus.circle", "left out");

  const notices: ApplyViewModel["notices"] = [];
  if (inPlace && conversions > 0) notices.push({ tone: "orange", text: "Converted files replace the originals on the stick. Keep a copy if you need the originals." });
  if (inPlace && library.hasExport) notices.push({ tone: "neutral", text: "Tracks rekordbox already analysed keep their cue points and waveforms. The current library is backed up first." });
  if ((planner?.sets.length ?? 0) + (planner?.gigs.length ?? 0) > 0) notices.push({ tone: "neutral", text: "Your sets and gigs are saved on the stick, so they travel with it." });

  let run: ApplyViewModel["run"] = null;
  if (running) {
    const f = fraction(progress, engine);
    const stageOf = progress?.task ?? "export-tracks";
    const order = ["export-tracks", "export-library", ...(engine ? ["export-engine"] : []), "export-done"];
    const at = Math.max(0, order.indexOf(stageOf));
    const labels: Record<string, string> = {
      "export-tracks": "Prepare the tracks",
      "export-library": "Write the Pioneer library",
      "export-engine": "Write the Engine DJ library",
      "export-done": "Finish up",
    };
    const elapsed = a.startedAt ? (a.now - a.startedAt) / 1000 : 0;
    run = {
      fraction: f,
      percent: `${Math.round(f * 100)}%`,
      stage: stageOf === "export-tracks" ? "Preparing tracks" : stageOf === "export-library" ? "Writing the Pioneer library" : stageOf === "export-engine" ? "Writing the Engine DJ library" : "Finishing",
      detail: progress && stageOf === "export-tracks" && progress.total > 0 ? `${progress.done} of ${n(progress.total, "track")}${progress.current ? ` · ${progress.current}` : ""}` : "",
      eta: f > 0.04 && elapsed > 3 ? etaText((elapsed / f) * (1 - f)) : "",
      steps: order.map((id, i) => ({ label: labels[id], state: i < at ? "done" : i === at ? "now" : "next" })),
    };
  }

  return {
    phase: running ? "running" : "review",
    title: running ? "Applying Changes" : "Apply Changes",
    where: { verb: inPlace ? "Writes to" : "Saves a copy to", name, path },
    tiles,
    notices,
    error: a.error,
    run,
    report: null,
    revealLabel,
    empty: false,
  };
}
