// What the quality check found for a track: from the audio (the analysis) and from the
// file's own details (bitrate, sample rate). Shared by the list, the inspector and Stats.
import type { QualityIssue, TrackItem } from "./api";

/** Lossy files under this bitrate sound dull on a club system. */
const LOW_BITRATE = 256;

export function qualityIssues(t: TrackItem): QualityIssue[] {
  const out: QualityIssue[] = [...(t.analysis?.issues ?? [])];
  if (!t.info.lossless && t.info.bitrate > 0 && t.info.bitrate < LOW_BITRATE) {
    out.push({ kind: "lowBitrate", text: `${t.info.bitrate} kbps: below ${LOW_BITRATE}, the highs get thin on a big system. Look for a 320 kbps or lossless copy.` });
  }
  if (t.info.sampleRate > 48_000) {
    out.push({ kind: "highRate", text: `${Math.round(t.info.sampleRate / 100) / 10} kHz: CDJ-2000NXS and older players can't play it. Convert to 44.1 or 48 kHz in Settings → File Format.` });
  }
  return out;
}

/** Whether the audio has been checked (analysis from this version on). */
export const qualityChecked = (t: TrackItem) => t.analysis?.peakDb != null;

/** Loudness relative to the stick's median, in dB: how much the gain needs turning. */
export function loudnessOffset(t: TrackItem, median: number | null): number | null {
  const l = t.analysis?.lufs;
  return l == null || median == null ? null : Math.round((l - median) * 10) / 10;
}

export function median(values: number[]): number | null {
  if (!values.length) return null;
  const v = [...values].sort((a, b) => a - b);
  const m = Math.floor(v.length / 2);
  return v.length % 2 ? v[m] : (v[m - 1] + v[m]) / 2;
}

/** The inspector's Quality card, worked out once: the web inspector draws it, and the
 *  native one on macOS (Inspector.swift) gets it as JSON. */
export interface QualityView {
  /** "Club quality", "Good", "Thin", "Has problems". */
  grade: string;
  tone: "green" | "orange" | "red";
  /** "MP3 · 128 kbps · 44.1 kHz" */
  format: string;
  /** Where the file sits on Lower, 256, 320, Lossless (0–3). */
  tier: number;
  /** How far the highs reach, 0–1 of 22 kHz, and in words; null before the audio check. */
  range: { fraction: number; text: string; tone: "green" | "orange" | "red" } | null;
  checks: { label: string; state: "ok" | "warn" | "bad" | "unknown" }[];
  /** The advice for each problem found. */
  advice: { text: string; serious: boolean }[];
  checked: boolean;
}

const SERIOUS_KINDS = new Set(["fakeLossless", "lowSource", "lowBitrate", "clipping", "silentChannel"]);
export const QUALITY_TIERS = ["Lower", "256", "320", "Lossless"];

export function qualityView(t: TrackItem): QualityView {
  const issues = qualityIssues(t);
  const checked = qualityChecked(t);
  const has = (...k: string[]) => issues.some((i) => k.includes(i.kind));
  const tier = t.info.lossless ? 3 : t.info.bitrate >= 300 ? 2 : t.info.bitrate >= 256 ? 1 : 0;
  const serious = issues.some((i) => SERIOUS_KINDS.has(i.kind));
  const grade = serious ? (has("clipping", "silentChannel") ? "Has problems" : "Thin") : issues.length ? "Good" : tier >= 2 && checked ? "Club quality" : "Good";
  const tone = serious ? "red" : issues.length || !checked ? "orange" : "green";
  const rate = t.info.sampleRate ? `${Math.round(t.info.sampleRate / 100) / 10} kHz` : "";
  const bits = t.info.lossless ? (t.info.bitDepth ? `${t.info.bitDepth}-bit` : "") : t.info.bitrate ? `${t.info.bitrate} kbps` : "";
  const format = [(t.info.format || t.fileName.split(".").pop() || "").toUpperCase(), bits, rate].filter(Boolean).join(" · ");
  const cutoff = t.analysis?.cutoffHz ?? null;
  const range: QualityView["range"] = !checked
    ? null
    : cutoff
      ? { fraction: Math.min(1, cutoff / 22_000), text: `Highs stop at ${Math.round(cutoff / 100) / 10} kHz`, tone: cutoff < 17_000 ? "red" : cutoff < 19_500 ? "orange" : "green" }
      : has("fakeLossless", "lowSource")
        ? { fraction: 0.75, text: "The highs stop early", tone: "red" }
        : { fraction: 1, text: "Full range, up to 20 kHz and beyond", tone: "green" };
  const st = (bad: boolean, warn = false): QualityView["checks"][number]["state"] => (!checked ? "unknown" : bad ? "bad" : warn ? "warn" : "ok");
  const checks: QualityView["checks"] = [
    { label: "Bitrate", state: has("lowBitrate") ? "bad" : tier === 1 ? "warn" : "ok" },
    { label: "Frequency range", state: st(has("fakeLossless", "lowSource")) },
    { label: "No clipping", state: st(has("clipping")) },
    { label: "Stereo", state: st(has("silentChannel"), has("mono")) },
    { label: "No long silence", state: st(false, has("leadingSilence", "trailingSilence")) },
    { label: "Plays on every CDJ", state: has("highRate", "heAac") ? "warn" : "ok" },
  ];
  return { grade: checked || issues.length ? grade : "Not checked yet", tone, format, tier, range, checks, advice: issues.map((i) => ({ text: i.text, serious: SERIOUS_KINDS.has(i.kind) })), checked };
}
