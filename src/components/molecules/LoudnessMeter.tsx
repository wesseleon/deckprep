import type { CSSProperties } from "react";

/** The scale the meter shows, in LUFS: quiet older records to today's loudest club masters. */
export const LUFS_MIN = -20;
export const LUFS_MAX = -4;
const at = (lufs: number) => `${Math.max(0, Math.min(100, ((lufs - LUFS_MIN) / (LUFS_MAX - LUFS_MIN)) * 100))}%`;

/** How loud a track is against the rest of the stick, so the gain needs no guessing. */
export function LoudnessMeter({ lufs, peakDb, median }: { lufs: number; peakDb?: number | null; median: number | null }) {
  const offset = median == null ? null : Math.round((lufs - median) * 10) / 10;
  const advice =
    offset == null || Math.abs(offset) < 1.5
      ? "As loud as most of this stick."
      : offset > 0
        ? `${offset.toFixed(1)} dB louder than most of this stick: turn the gain down a little.`
        : `${(-offset).toFixed(1)} dB quieter than most of this stick: turn the gain up a little.`;
  return (
    <div className="loudness" style={{ "--level": at(lufs), "--median": median == null ? "-100%" : at(median) } as CSSProperties}>
      <div className="loudness__values">
        <span className="loudness__lufs">
          {lufs.toFixed(1)} <small>LUFS</small>
        </span>
        {peakDb != null && <span className="loudness__peak">Peak {peakDb > -0.05 ? "0.0" : peakDb.toFixed(1)} dBFS</span>}
      </div>
      <div className="loudness__track" role="meter" aria-valuemin={LUFS_MIN} aria-valuemax={LUFS_MAX} aria-valuenow={lufs} aria-label="Loudness">
        <span className="loudness__fill" />
        {median != null && <span className="loudness__median" title={`Most of this stick: ${median.toFixed(1)} LUFS`} />}
      </div>
      <p className="loudness__advice">{advice}</p>
    </div>
  );
}
