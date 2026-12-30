import { useState } from "react";
import type { Playlist } from "../../api";
import { Button, Spinner, TextField } from "../atoms";
import { Dialog } from "../molecules";

export function ImportDialog({ onImport, onClose }: { onImport: (url: string) => Promise<Playlist>; onClose: () => void }) {
  const [url, setUrl] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [result, setResult] = useState<Playlist | null>(null);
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
          <p className="settings__note">Paste a Spotify or SoundCloud playlist link. Tracks are matched to your files, which then get the playlist’s titles, artists and covers to review.</p>
          <TextField autoFocus placeholder="https://open.spotify.com/playlist/…" value={url} onChange={(e) => setUrl(e.target.value)} />
          {busy && (
            <p className="inline">
              <Spinner /> Reading the playlist and matching tracks…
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
