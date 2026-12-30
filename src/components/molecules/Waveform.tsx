import { useEffect, useRef } from "react";
import { decodeWaveform } from "../../waveform";

interface Props {
  /** 400 columns of low, mid, high (0–255), base64. */
  data: string;
  /** Where the playhead is, 0–1, or null when the track isn't loaded. */
  position?: number | null;
  /** Clicked at a point, 0–1. */
  onSeek?: (at: number) => void;
  label?: string;
}

/**
 * The 3-band waveform as the CDJ-3000 draws it: bass in blue, mids in amber and highs in
 * white, each drawn over the one before, mirrored around the middle.
 */
export function Waveform({ data, position = null, onSeek, label = "Waveform" }: Props) {
  const canvas = useRef<HTMLCanvasElement>(null);
  useEffect(() => {
    const c = canvas.current;
    if (!c || !data) return;
    const cols = decodeWaveform(data);
    const draw = () => {
      const css = getComputedStyle(c);
      const ratio = window.devicePixelRatio || 1;
      const w = Math.max(1, Math.round(c.clientWidth * ratio));
      const h = Math.max(1, Math.round(c.clientHeight * ratio));
      c.width = w;
      c.height = h;
      const g = c.getContext("2d");
      if (!g) return;
      g.clearRect(0, 0, w, h);
      const n = cols.length / 3;
      const mid = h / 2;
      const colours = ["--wave-low", "--wave-mid", "--wave-high"].map((v) => css.getPropertyValue(v).trim());
      // Mids and highs drawn a little narrower, so the bass shows around them.
      const scale = [1, 0.85, 0.6];
      for (let band = 0; band < 3; band++) {
        g.fillStyle = colours[band];
        for (let x = 0; x < w; x++) {
          const i = Math.min(n - 1, Math.floor((x / w) * n));
          const v = (cols[i * 3 + band] / 255) * mid * scale[band];
          if (v >= 0.5) g.fillRect(x, mid - v, 1, v * 2);
        }
      }
    };
    draw();
    const ro = new ResizeObserver(draw);
    ro.observe(c);
    const theme = matchMedia("(prefers-color-scheme: dark)");
    theme.addEventListener("change", draw);
    return () => {
      ro.disconnect();
      theme.removeEventListener("change", draw);
    };
  }, [data]);
  if (!data) return null;
  return (
    <div
      className={onSeek ? "waveform waveform--seek" : "waveform"}
      role={onSeek ? "slider" : "img"}
      aria-label={label}
      {...(onSeek ? { "aria-valuemin": 0, "aria-valuemax": 100, "aria-valuenow": Math.round((position ?? 0) * 100), tabIndex: -1 } : {})}
      onPointerDown={
        onSeek
          ? (e) => {
              const r = e.currentTarget.getBoundingClientRect();
              onSeek(Math.max(0, Math.min(1, (e.clientX - r.left) / r.width)));
            }
          : undefined
      }
    >
      <canvas ref={canvas} className="waveform__canvas" aria-hidden />
      {position !== null && <span className="waveform__playhead" style={{ left: `${position * 100}%` }} aria-hidden />}
    </div>
  );
}
