// The Apply window: what will be written, then a ring filling up with the steps ticking
// off, then a summary. On macOS it's a native sheet (Apply.swift) fed the same view.
import { useEffect, useMemo, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { api, type LibraryView, type Planner, type Progress, type Report, type Settings } from "../../api";
import { applyView, type ApplyViewModel } from "../../applyView";
import { Button, Icon, ProgressRing } from "../atoms";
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
  /** macOS: the native sheet draws it. */
  native?: boolean;
}

export function ApplyDialog(p: Props) {
  // A clock for the time left, ticking only while it runs.
  const [now, setNow] = useState(Date.now());
  const started = useRef<number | null>(null);
  if (p.running && started.current === null) started.current = Date.now();
  if (!p.running) started.current = null;
  useEffect(() => {
    if (!p.running) return;
    const id = setInterval(() => setNow(Date.now()), 1000);
    return () => clearInterval(id);
  }, [p.running]);

  const view = useMemo(
    () => applyView({ ...p, startedAt: started.current, now }),
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [p.library, p.planner, p.settings, p.progress, p.report, p.error, p.running, now, p.platform],
  );

  // The native sheet gets the view on every change and answers with "apply" events.
  const latest = useRef(p);
  latest.current = p;
  useEffect(() => {
    if (!p.native) return;
    const un = listen<{ op: string }>("apply", ({ payload: e }) => {
      const q = latest.current;
      if (e.op === "apply") q.onApply();
      else if (e.op === "close") q.onClose();
      else if (e.op === "reveal" && q.report) q.onReveal(q.report.destination);
    });
    return () => void un.then((f) => f());
  }, [p.native]);
  useEffect(() => {
    if (p.native) api.nativeApply({ open: true, ...view }).catch(() => {});
  }, [p.native, view]);
  useEffect(() => () => void (p.native && api.nativeApply({ open: false }).catch(() => {})), [p.native]);
  if (p.native) return null;

  return <WebApply view={view} {...p} />;
}

function WebApply({ view, running, onApply, onClose, onReveal }: Props & { view: ApplyViewModel }) {
  const footer =
    view.phase === "done" ? (
      <>
        <Button onClick={() => view.report && onReveal(view.report.destination)}>{view.revealLabel}</Button>
        <Button variant="primary" onClick={onClose}>
          Done
        </Button>
      </>
    ) : (
      <>
        <Button onClick={onClose} disabled={running}>
          Cancel
        </Button>
        <Button variant="primary" onClick={onApply} disabled={running}>
          {running ? "Applying…" : "Apply"}
        </Button>
      </>
    );

  return (
    <Dialog title={view.title} onClose={running ? undefined : onClose} footer={footer}>
      <div className="apply">
        {view.phase === "done" && view.report && (
          <div className={view.report.ok ? "apply__result apply__result--ok" : "apply__result apply__result--warn"}>
            <Icon name={view.report.ok ? "check" : "alert"} />
          </div>
        )}
        <div className="apply__where">
          <span className="apply__where-icon">
            <Icon name="drive" />
          </span>
          <span className="apply__where-text">
            <span className="apply__where-verb">{view.where.verb}</span>
            <strong>{view.where.name}</strong>
            <span className="apply__where-path" title={view.where.path}>
              {"\u200E" + view.where.path}
            </span>
          </span>
        </div>

        {view.run ? (
          <div className="apply__run" role="status" aria-live="polite">
            <ProgressRing fraction={view.run.fraction} label={view.run.percent} />
            <div className="apply__run-text">
              <strong>{view.run.stage}</strong>
              <span className="apply__run-detail">{view.run.detail || "\u00a0"}</span>
              <span className="apply__run-eta">{view.run.eta || "\u00a0"}</span>
              <ol className="apply__steps">
                {view.run.steps.map((s) => (
                  <li key={s.label} className={`apply__step apply__step--${s.state}`}>
                    <span className="apply__step-mark">{s.state === "done" ? <Icon name="check" small /> : s.state === "now" ? <span className="spinner spinner--small" /> : null}</span>
                    {s.label}
                  </li>
                ))}
              </ol>
            </div>
          </div>
        ) : (
          view.tiles.length > 0 && (
            <ul className="apply__tiles">
              {view.tiles.map((t) => (
                <li key={t.label} className={t.tone ? `apply__tile apply__tile--${t.tone}` : "apply__tile"}>
                  <span className="apply__tile-icon">
                    <Icon name={t.icon} small />
                  </span>
                  <span className="apply__tile-value">{t.value}</span>
                  <span className="apply__tile-label">{t.label}</span>
                </li>
              ))}
            </ul>
          )
        )}

        {!view.run &&
          view.notices.map((n) => (
            <p key={n.text} className={n.tone === "neutral" ? "notice" : `notice notice--${n.tone}`}>
              {n.text}
            </p>
          ))}
        {view.error && <p className="notice notice--red">{view.error}</p>}

        {view.report && view.report.errors.length > 0 && (
          <details className="apply__list" open={view.report.errors.length <= 5}>
            <summary>{view.report.errors.length === 1 ? "1 file wasn’t changed" : `${view.report.errors.length} files weren’t changed`}</summary>
            <ul className="summary summary--errors">
              {view.report.errors.map((e) => (
                <li key={e.id}>
                  <strong>{e.id}</strong>: {e.text}
                </li>
              ))}
            </ul>
          </details>
        )}
        {view.report && view.report.notes.length > 0 && (
          <details className="apply__list">
            <summary>{view.report.notes.length === 1 ? "1 file with a step left out" : `${view.report.notes.length} files with a step left out`}</summary>
            <ul className="summary summary--scroll">
              {view.report.notes.map((e) => (
                <li key={e.id}>
                  <strong>{e.id}</strong>: {e.text}
                </li>
              ))}
            </ul>
          </details>
        )}
        {view.report && <p className="settings__note">{view.report.line}</p>}
      </div>
    </Dialog>
  );
}
