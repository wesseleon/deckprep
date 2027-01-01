// Above the Quality Check list: how healthy the music is at a glance. A score ring, the
// files by sound quality as one bar, and a tile per kind of problem that narrows the list.
import { useMemo } from "react";
import type { TrackItem } from "../../api";
import { qualityChecked, qualityIssues } from "../../quality";
import { Button, Icon, ProgressRing, type IconName } from "../atoms";
import { ISSUE_NAMES } from "./Stats";

const ISSUE_ICON: Record<string, IconName> = {
  fakeLossless: "seal",
  lowSource: "wave",
  lowBitrate: "wave",
  clipping: "alert",
  mono: "volume",
  silentChannel: "volume",
  leadingSilence: "pause",
  trailingSilence: "pause",
  highRate: "disc",
  heAac: "convert",
};
/** What a DJ hears on a club system: these matter most. */
const SERIOUS = new Set(["fakeLossless", "lowSource", "lowBitrate", "clipping", "silentChannel"]);

/** Sound quality tiers for the bar, best first. */
const TIERS = [
  { id: "lossless", label: "Lossless" },
  { id: "320", label: "320 kbps" },
  { id: "256", label: "256 kbps" },
  { id: "low", label: "Lower" },
] as const;

function tierOf(t: TrackItem): (typeof TIERS)[number]["id"] {
  if (t.info.lossless) return "lossless";
  if (t.info.bitrate >= 300) return "320";
  if (t.info.bitrate >= 256) return "256";
  return "low";
}

export function QualityPanel({ tracks, kind, onKind, onCheck, busy }: { tracks: TrackItem[]; kind: string | null; onKind: (kind: string | null) => void; onCheck: (ids: string[]) => void; busy: boolean }) {
  const s = useMemo(() => {
    const checked = tracks.filter(qualityChecked);
    const flagged = tracks.filter((t) => qualityIssues(t).length > 0);
    const clean = checked.filter((t) => qualityIssues(t).length === 0).length;
    const counts = new Map<string, number>();
    for (const t of tracks) for (const i of qualityIssues(t)) counts.set(i.kind, (counts.get(i.kind) ?? 0) + 1);
    const issues = [...counts.entries()].sort((a, b) => Number(SERIOUS.has(b[0])) - Number(SERIOUS.has(a[0])) || b[1] - a[1]);
    const tiers = TIERS.map((x) => ({ ...x, count: tracks.filter((t) => tierOf(t) === x.id).length }));
    return { checked: checked.length, flagged: flagged.length, clean, issues, tiers, unchecked: tracks.filter((t) => !qualityChecked(t)).map((t) => t.id) };
  }, [tracks]);

  const score = s.checked ? s.clean / s.checked : 0;
  const tone = score >= 0.85 ? "green" : score >= 0.6 ? "orange" : "red";
  const most = Math.max(1, ...s.issues.map(([, c]) => c));
  const total = Math.max(1, tracks.length);

  return (
    <section className="quality-panel" aria-label="Quality at a glance">
      <div className="quality-panel__score">
        <ProgressRing fraction={score} label={s.checked ? `${Math.round(score * 100)}%` : "–"} tone={s.checked ? tone : undefined} />
        <div className="quality-panel__score-text">
          <strong>{s.checked ? (tone === "green" ? "Sounds good" : tone === "orange" ? "Worth a look" : "Needs work") : "Not checked yet"}</strong>
          <span>{s.checked ? `${s.clean} of ${s.checked} checked tracks have no problems.` : "Check the audio to find clipping, fake lossless files and more."}</span>
          {s.unchecked.length > 0 && (
            <Button disabled={busy} onClick={() => onCheck(s.unchecked)}>
              Check {s.unchecked.length === 1 ? "1 Track" : `${s.unchecked.length} Tracks`}
            </Button>
          )}
        </div>
      </div>

      <div className="quality-panel__tiers" aria-label="Files by sound quality">
        <div className="quality-panel__bar">
          {s.tiers.map((t) => t.count > 0 && <span key={t.id} className={`quality-panel__seg quality-panel__seg--${t.id}`} style={{ flexGrow: t.count }} title={`${t.label}: ${t.count}`} />)}
        </div>
        <ul className="quality-panel__legend">
          {s.tiers.map((t) => (
            <li key={t.id}>
              <span className={`quality-panel__swatch quality-panel__seg--${t.id}`} />
              {t.label} <span className="quality-panel__pct">{Math.round((t.count / total) * 100)}%</span>
            </li>
          ))}
        </ul>
      </div>

      {s.issues.length > 0 && (
        <ul className="quality-panel__issues" aria-label="Problems found">
          {s.issues.map(([k, c]) => (
            <li key={k}>
              <button
                type="button"
                className={["quality-panel__issue", SERIOUS.has(k) && "quality-panel__issue--serious", kind === k && "quality-panel__issue--on"].filter(Boolean).join(" ")}
                aria-pressed={kind === k}
                onClick={() => onKind(kind === k ? null : k)}
                title={kind === k ? "Show every problem again" : "Show only these"}
              >
                <span className="quality-panel__issue-icon">
                  <Icon name={ISSUE_ICON[k] ?? "alert"} small />
                </span>
                <span className="quality-panel__issue-name">{ISSUE_NAMES[k] ?? k}</span>
                <span className="quality-panel__issue-count">{c}</span>
                <span className="quality-panel__issue-bar">
                  <span style={{ width: `${(c / most) * 100}%` }} />
                </span>
              </button>
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}
