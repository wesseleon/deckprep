import { needOf, type LibraryView, type Planner, type Progress, type Report, type Settings } from "../../api";
import { Button, ProgressBar } from "../atoms";
import { Dialog } from "../molecules";

interface Props {
  library: LibraryView;
  planner?: Planner | null;
  settings: Settings;
  progress: Progress | null;
  report: Report | null;
  error: string | null;
  running: boolean;
  onApply: () => void;
  onClose: () => void;
  onReveal: (path: string) => void;
  platform: string;
}

const STAGE: Record<string, string> = {
  "export-tracks": "Preparing tracks",
  "export-library": "Writing the library",
  "export-engine": "Writing the Engine DJ library",
  "export-done": "Done",
};

export function ApplyDialog({ library, planner, settings, progress, report, error, running, onApply, onClose, onReveal, platform }: Props) {
  const live = library.tracks.filter((t) => !t.skip);
  const process = live.filter((t) => needOf(t) === "process").length;
  const pending = live.filter((t) => needOf(t) === "pending").length;
  const covers = live.filter((t) => t.proposedArt).length;
  const conversions = live.filter((t) => t.convertTo).length;
  const renames = live.filter((t) => t.fixExtension && !t.convertTo).length;
  const skipped = library.tracks.length - live.length;
  // Made here (imports, gig crates) or smart crates: written to the stick as playlists.
  const madeHere = library.playlists.filter((p) => p.source !== "folder" && p.source !== "stick");
  const crates = (planner?.crates ?? []).filter((c) => !library.playlists.some((p) => p.name === c.name));
  const playlists = madeHere.length + crates.length;
  const plans = (planner?.sets.length ?? 0) + (planner?.gigs.length ?? 0) + (planner?.crates.length ?? 0);
  const inPlace = !settings.destination;
  const where = settings.destination ?? library.root ?? "";

  if (report) {
    return (
      <Dialog
        title={report.errors.length ? "Applied, with problems" : "All set"}
        onClose={onClose}
        footer={
          <>
            <Button onClick={() => onReveal(report.destination)}>{platform === "macos" ? "Show in Finder" : platform === "windows" ? "Show in Explorer" : "Show in Files"}</Button>
            <Button variant="primary" onClick={onClose}>
              Done
            </Button>
          </>
        }
      >
        <ul className="summary">
          <li>{report.tracks} tracks in the library, {report.playlists} playlists</li>
          {report.analysed > 0 && <li>{report.analysed} analysed for the players (beat grid, waveforms)</li>}
          {report.tagsWritten > 0 && <li>Tags written to {report.tagsWritten} files</li>}
          {report.converted > 0 && <li>{report.converted} converted</li>}
          {report.copied > 0 && <li>{report.copied} copied</li>}
          {report.engineTracks != null && <li>Engine DJ library written for Denon and Numark players ({report.engineTracks} tracks)</li>}
          {report.backup && <li>The previous library is backed up in PIONEER/DECKPREP</li>}
        </ul>
        {report.errors.length > 0 && (
          <div className="notice notice--red">
            <p>These weren’t changed:</p>
            <ul className="summary summary--errors">
              {report.errors.map(([id, e]) => (
                <li key={id}>
                  <strong>{id}</strong>: {e}
                </li>
              ))}
            </ul>
          </div>
        )}
        {report.notes?.length > 0 && (
          <div className="notice">
            <p>On the stick, with a step left out:</p>
            <ul className="summary">
              {report.notes.map(([id, note]) => (
                <li key={id}>
                  <strong>{id}</strong>: {note}
                </li>
              ))}
            </ul>
          </div>
        )}
        <p className="settings__note">Eject the stick before you unplug it.</p>
      </Dialog>
    );
  }

  return (
    <Dialog
      title="Apply changes"
      onClose={running ? undefined : onClose}
      footer={
        <>
          <Button onClick={onClose} disabled={running}>
            Cancel
          </Button>
          <Button variant="primary" onClick={onApply} disabled={running}>
            {running ? "Applying…" : "Apply"}
          </Button>
        </>
      }
    >
      <p>
        {inPlace ? "Writes to" : "Saves a copy to"} <strong>{where}</strong>.
      </p>
      <ul className="summary">
        {process > 0 && <li>{process} tracks get analysis files so players show waveforms, BPM and beat grids</li>}
        {pending > 0 && <li>{pending} tracks get new details</li>}
        {covers > 0 && <li>{covers} new covers</li>}
        {conversions > 0 && <li>{conversions} files converted to {settings.output.format.toUpperCase()}</li>}
        {renames > 0 && <li>{renames} files renamed to match what they really are</li>}
        {playlists > 0 && <li>{playlists === 1 ? "1 playlist" : `${playlists} playlists`}, from your crates and imports</li>}
        {plans > 0 && <li>Your sets, gigs and smart crates are saved on the stick, so they travel with it</li>}
        {skipped > 0 && <li>{skipped} left out</li>}
      </ul>
      {inPlace && conversions > 0 && <p className="notice notice--orange">Converted files replace the originals on the stick. Keep a copy if you need the originals.</p>}
      {inPlace && library.hasExport && <p className="notice">Tracks rekordbox already analysed keep their cue points and waveforms. The current library is backed up first.</p>}
      {error && <p className="notice notice--red">{error}</p>}
      {running && progress && (
        <div className="apply-progress">
          <ProgressBar value={progress.done} max={progress.total} />
          <span>
            {STAGE[progress.task] ?? "Working"} {progress.total > 1 && `${progress.done} of ${progress.total}`} {progress.current && `· ${progress.current}`}
          </span>
        </div>
      )}
    </Dialog>
  );
}
