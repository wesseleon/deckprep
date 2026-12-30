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
