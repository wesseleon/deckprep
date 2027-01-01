import { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { open } from "@tauri-apps/plugin-dialog";
import { api, DJ_APP_NAME, type FoundLibrary, type ImportSummary, type Playlist } from "../../api";
import { Button, Icon, Spinner } from "../atoms";
import { Dialog } from "../molecules";

type Tab = "link" | "app";

interface Props {
  onImport: (url: string) => Promise<Playlist>;
  onImportLibrary: (path: string) => Promise<ImportSummary>;
  onClose: () => void;
  /** macOS: show a native AppKit sheet (Liquid Glass) and draw nothing here. */
  native?: boolean;
}

const plural = (n: number, one: string, many = `${one}s`) => `${n} ${n === 1 ? one : many}`;

/** "/Users/dj/Documents/Native Instruments/Traktor 3.11.1/collection.nml" → "~/Documents/…/collection.nml" */
const shortPath = (p: string) => {
  const home = p.replace(/^\/Users\/[^/]+|^\/home\/[^/]+|^[A-Z]:\\Users\\[^\\]+/, "~");
  const parts = home.split(/[/\\]/);
  return parts.length > 4 ? [...parts.slice(0, 2), "…", ...parts.slice(-2)].join("/") : home;
};

export function ImportDialog({ onImport, onImportLibrary, onClose, native }: Props) {
  const [tab, setTab] = useState<Tab>("link");
  const [url, setUrl] = useState("");
  const [busy, setBusy] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [result, setResult] = useState<Playlist | null>(null);
  const [summary, setSummary] = useState<ImportSummary | null>(null);
  const [found, setFound] = useState<FoundLibrary[] | null>(null);
  const pasted = url.includes("\n");

  useEffect(() => {
    if ((native || tab === "app") && !found) api.findLibraries().then(setFound, () => setFound([]));
  }, [native, tab, found]);

  const run = async (key: string, job: () => Promise<void>) => {
    setBusy(key);
    setError(null);
    try {
      await job();
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(null);
    }
  };
  const submit = () => run("link", async () => setResult(await onImport(url.trim())));
  const importFrom = (path: string) => run(path, async () => setSummary(await onImportLibrary(path)));
  const chooseFile = async () => {
    const p = await open({ title: "Choose a rekordbox XML file or Traktor collection", filters: [{ name: "rekordbox or Traktor library", extensions: ["xml", "nml"] }] });
    if (typeof p === "string") importFrom(p);
  };
  const chooseFolder = async () => {
    const p = await open({ directory: true, title: "Choose a _Serato_ folder, or the drive that holds one" });
    if (typeof p === "string") importFrom(p);
  };
  const done = result || summary;

  // The native sheet gets the whole state on every change and answers with "import" events.
  useEffect(() => {
    if (!native) return;
    const un = listen<{ op: string; text?: string; path?: string }>("import", ({ payload: e }) => {
      if (e.op === "close") onClose();
      else if (e.op === "link" && e.text) run("link", async () => setResult(await onImport(e.text!)));
      else if (e.op === "library" && e.path) importFrom(e.path);
    });
    return () => void un.then((f) => f());
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [native]);
  useEffect(() => {
    if (!native) return;
    const view = summary ? summaryView(summary) : result ? playlistView(result) : undefined;
    const libs = found?.map((f) => ({ app: f.app, name: DJ_APP_NAME[f.app], path: f.path, short: shortPath(f.path) }));
    api.nativeImport({ open: true, busy, error, found: libs, result: view }).catch(() => {});
  }, [native, busy, error, found, result, summary]);
  useEffect(() => () => void (native && api.nativeImport({ open: false }).catch(() => {})), [native]);
  if (native) return null;

  return (
    <Dialog
      title="Import"
      centered={!done}
      onClose={onClose}
      footer={
        done ? (
          <Button variant="primary" onClick={onClose}>
            Done
          </Button>
        ) : tab === "link" ? (
          <>
            <Button onClick={onClose}>Cancel</Button>
            <Button variant="primary" onClick={submit} disabled={!url.trim() || !!busy}>
              Import
            </Button>
          </>
        ) : (
          <>
            <span className="dialog__footer-lead">
              <Button onClick={chooseFolder} disabled={!!busy}>
                Choose Serato Folder…
              </Button>
              <Button onClick={chooseFile} disabled={!!busy}>
                Choose File…
              </Button>
            </span>
            <Button onClick={onClose}>Cancel</Button>
          </>
        )
      }
    >
      {!done && (
        <div className="segmented segmented--text import__tabs" role="tablist" aria-label="Import from">
          {(
            [
              ["link", "Playlist"],
              ["app", "DJ App"],
            ] as const
          ).map(([id, label]) => (
            <button key={id} type="button" role="tab" aria-selected={tab === id} className={tab === id ? "segmented__item segmented__item--on" : "segmented__item"} onClick={() => (setTab(id), setError(null))}>
              {label}
            </button>
          ))}
        </div>
      )}

      {summary ? (
        <ImportResult s={summary} />
      ) : result ? (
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
      ) : tab === "link" ? (
        <form
          onSubmit={(e) => {
            e.preventDefault();
            submit();
          }}
        >
          <p className="settings__note">
            Paste a Spotify, Deezer or SoundCloud playlist link, or a SoundCloud track link. Tracks are matched to your files, which then get the playlist’s titles, artists and covers to review. Public SoundCloud sets need no account or app.
          </p>
          <p className="settings__note">
            For a tracklist from anywhere, select the track list on the page, copy it and paste it here. Deckprep finds the files and makes the playlist; their tags stay as they are.
          </p>
          <textarea
            className="text-field text-field--area"
            autoFocus
            data-autofocus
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
        </form>
      ) : (
        <>
          <p className="settings__note">
            Brings tags, hot cues, ratings and playlists from rekordbox, Traktor or Serato into the open tracks. Only what a track is missing is filled in, five stars become a favourite, and everything shows up for review before Apply.
          </p>
          {found === null ? (
            <p className="inline">
              <Spinner /> Looking for libraries…
            </p>
          ) : found.length > 0 ? (
            <ul className="import__list" aria-label="Libraries found">
              {found.map((f) => (
                <li key={f.path} className="import__row">
                  <Icon name={f.app === "serato" ? "folder" : "doc"} />
                  <span className="import__text">
                    <span className="import__app">{DJ_APP_NAME[f.app]}</span>
                    <span className="import__path" title={f.path}>
                      {shortPath(f.path)}
                    </span>
                  </span>
                  {busy === f.path ? (
                    <Spinner />
                  ) : (
                    <Button onClick={() => importFrom(f.path)} disabled={!!busy}>
                      Import
                    </Button>
                  )}
                </li>
              ))}
            </ul>
          ) : (
            <p className="settings__note">No libraries found in their usual places. Choose one below.</p>
          )}
          <p className="settings__note">rekordbox keeps its own library locked: in rekordbox, choose File → Export Collection in xml format, then choose that file here.</p>
          {busy && busy !== "link" && !found?.some((f) => f.path === busy) && (
            <p className="inline">
              <Spinner /> Reading the library and matching tracks…
            </p>
          )}
        </>
      )}
      {error && <p className="notice notice--red">{error}</p>}
    </Dialog>
  );
}

const summaryRows = (s: ImportSummary): [string, string][] => [
    ["Tracks matched", `${s.matched} of ${s.found}`],
    ["Details filled in", plural(s.details, "track")],
    ["Hot cues added", plural(s.cues, "track")],
    ["New favourites", String(s.favorites)],
    ["Playlists", String(s.playlists)],
  ];
const summaryLine = (s: ImportSummary) => (s.matched ? " is in. Check the changes, then Apply to write them." : ": none of its tracks are open here.");
const summaryView = (s: ImportSummary) => ({ title: DJ_APP_NAME[s.app], line: summaryLine(s), rows: summaryRows(s).map(([label, value]) => ({ label, value })) });
const playlistView = (p: Playlist) => ({
  title: p.name,
  line: `: matched ${p.trackIds.length} of ${p.trackIds.length + p.missing.length} tracks.`,
  rows: [],
  missing: p.missing.map((m) => `${m.tags.artist} – ${m.tags.title}`),
});

function ImportResult({ s }: { s: ImportSummary }) {
  const rows = summaryRows(s);
  return (
    <>
      <p>
        <strong>{DJ_APP_NAME[s.app]}</strong>
        {summaryLine(s)}
      </p>
      <dl className="import__summary">
        {rows.map(([k, v]) => (
          <div key={k}>
            <dt>{k}</dt>
            <dd>{v}</dd>
          </div>
        ))}
      </dl>
    </>
  );
}
