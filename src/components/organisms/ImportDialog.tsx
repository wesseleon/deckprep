import { useState } from "react";
import type { Playlist } from "../../api";
import { Button, Spinner } from "../atoms";
import { Dialog } from "../molecules";

export function ImportDialog({ onImport, onClose }: { onImport: (url: string) => Promise<Playlist>; onClose: () => void }) {
  const [url, setUrl] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [result, setResult] = useState<Playlist | null>(null);
  const pasted = url.includes("\n");
  const submit = async () => {
    setBusy(true);
    setError(null);
    try {
      setResult(await onImport(url.trim()));
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  };
  return (
    <Dialog
      title="Import a playlist"
      onClose={onClose}
      footer={
        result ? (
          <Button variant="primary" onClick={onClose}>
            Done
          </Button>
        ) : (
          <>
            <Button onClick={onClose}>Cancel</Button>
            <Button variant="primary" onClick={submit} disabled={!url.trim() || busy}>
              Import
            </Button>
          </>
        )
      }
    >
      {!result ? (
        <form
          onSubmit={(e) => {
            e.preventDefault();
            submit();
          }}
        >
          <p className="settings__note">
            Paste a Spotify or Deezer playlist link, or a SoundCloud track link. Tracks are matched to your files, which then get the playlist’s titles, artists and covers to review.
          </p>
          <p className="settings__note">
            For a SoundCloud playlist, or a tracklist from anywhere, select the track list on the page, copy it and paste it here. Deckprep finds the files and makes the playlist; their tags stay as they are.
          </p>
          <textarea
            className="text-field text-field--area"
            autoFocus
            rows={pasted ? 8 : 1}
            placeholder="https://open.spotify.com/playlist/… or a pasted tracklist"
            value={url}
            onChange={(e) => setUrl(e.target.value)}
            onKeyDown={(e) => {
              // Return imports a link; a pasted list gets new lines.
              if (e.key === "Enter" && !pasted && !e.shiftKey) {
                e.preventDefault();
                submit();
              }
            }}
            spellCheck={false}
            aria-label="Playlist link or tracklist"
          />
          {busy && (
            <p className="inline">
              <Spinner /> {pasted ? "Matching tracks…" : "Reading the playlist and matching tracks…"}
            </p>
          )}
          {error && <p className="notice notice--red">{error}</p>}
        </form>
      ) : (
        <>
          <p>
            <strong>{result.name}</strong>: matched {result.trackIds.length} of {result.trackIds.length + result.missing.length} tracks.
          </p>
          {result.missing.length > 0 && (
            <>
              <p className="settings__note">Not found among your files:</p>
              <ul className="summary summary--scroll">
                {result.missing.map((m, i) => (
                  <li key={i}>
                    {m.tags.artist} – {m.tags.title}
                  </li>
                ))}
              </ul>
            </>
          )}
        </>
      )}
    </Dialog>
  );
}
