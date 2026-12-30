// The 3-band waveform of a track, fetched once per track and analysis.
import { useEffect, useState } from "react";
import { api, type TrackItem } from "./api";

const cache = new Map<string, string>();
const key = (t: TrackItem) => `${t.id}|${t.analysis?.duration ?? ""}|${t.analyzePath ?? ""}`;

/** 400 columns of low, mid, high (0–255) as base64, or "" when the track has none yet. */
export function useWaveform(t: TrackItem | null): string {
  const [data, setData] = useState(() => (t ? cache.get(key(t)) ?? "" : ""));
  useEffect(() => {
    if (!t) return setData("");
    const k = key(t);
    const hit = cache.get(k);
    if (hit !== undefined) return setData(hit);
    let live = true;
    setData("");
    api.getWaveform(t.id).then(
      (w) => {
        cache.set(k, w);
        if (live) setData(w);
      },
      () => {},
    );
    return () => {
      live = false;
    };
  }, [t && key(t)]);
  return data;
}

export const decodeWaveform = (b64: string) => Uint8Array.from(atob(b64), (c) => c.charCodeAt(0));
