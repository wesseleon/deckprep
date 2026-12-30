import type { Candidate } from "../../api";
import { Badge, Button } from "../atoms";

const SOURCE: Record<string, string> = { deezer: "Deezer", itunes: "Apple Music", spotify: "Spotify", soundcloud: "SoundCloud" };

export function CandidateRow({ c, onUse, busy }: { c: Candidate; onUse: (withArt: boolean) => void; busy?: boolean }) {
  const pct = Math.round(c.score * 100);
  const tone = pct >= 90 ? "green" : pct >= 70 ? "orange" : "neutral";
  const detail = [c.tags.album, c.tags.year, c.tags.genre].filter(Boolean).join(" · ");
  return (
    <div className="candidate">
      {c.artworkUrl ? <img className="candidate__art" src={c.artworkUrl} alt="" draggable={false} /> : <span className="candidate__art" />}
      <div className="candidate__text">
        <div className="candidate__title">
          {c.tags.artist} – {c.tags.title}
        </div>
        <div className="candidate__detail">{detail || "\u00a0"}</div>
        <div className="candidate__meta">
          <Badge tone={tone}>{pct}%</Badge>
          <span>{SOURCE[c.source] ?? c.source}</span>
        </div>
      </div>
      <div className="candidate__actions">
        <Button onClick={() => onUse(true)} disabled={busy}>
          Use
        </Button>
        {c.artworkUrl && (
          <Button variant="plain" onClick={() => onUse(false)} disabled={busy} title="Use the details but keep the current cover">
            Text only
          </Button>
        )}
      </div>
    </div>
  );
}
