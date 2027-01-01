import { openUrl } from "@tauri-apps/plugin-opener";
// The Settings window. One layout, three looks (tokens + platform CSS):
// macOS: a toolbar of panes in the title bar and grouped forms (HIG, macOS 26+);
// Windows: a navigation pane and settings cards (Fluent / WinUI 3);
// GNOME: a view switcher and boxed lists (libadwaita).
import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { ask, open } from "@tauri-apps/plugin-dialog";
import { n, toast } from "../../feedback";
import { getCurrentWindow, LogicalSize } from "@tauri-apps/api/window";
import { ACCENTS, api, onSettingsChanged, onSettingsPane, type OutputFormat, type SecretName, type Settings, type SettingsView } from "../../api";
import { Badge, Button, ColorDots, Icon, Popup, Switch, TextField, Toggle, type IconName } from "../atoms";
import { COLUMN_CHOICES, DEFAULT_COLUMNS, INSPECTOR_SECTIONS } from "../../columns";
import { PrefGroup, PrefRow } from "../molecules";
import { Toasts } from "./Toasts";
import { AI } from "../../ai";

export type Pane = "general" | "display" | "output" | "analysis" | "services" | "ai" | "privacy" | "updates";

const PANES: { id: Pane; label: string; icon: IconName }[] = [
  { id: "general", label: "General", icon: "gear" },
  { id: "display", label: "View", icon: "rows" },
  { id: "output", label: "File Format", icon: "doc" },
  { id: "analysis", label: "Analysis", icon: "wave" },
  { id: "services", label: "Services", icon: "link" },
  { id: "ai", label: "AI", icon: "sparkle" },
  { id: "privacy", label: "Privacy", icon: "shield" },
  { id: "updates", label: "Updates", icon: "refresh" },
];

const FORMAT_HINT: Record<OutputFormat, string> = {
  keep: "Every file stays in its own format.",
  flac: "Lossless, about half the size of WAV. Needs a CDJ-2000NXS2, CDJ-3000, XDJ-1000MK2 or newer.",
  wav: "Lossless and plays on every CDJ. Some players don’t show WAV tags.",
  aiff: "Lossless, plays on every CDJ, and keeps tags and covers well.",
  mp3: "Smallest files and plays everywhere, with some loss of quality.",
};

function Secret({ name, title, description, has, placeholder }: { name: SecretName; title: string; description?: string; has: boolean; placeholder?: string }) {
  const [value, setValue] = useState("");
  return (
    <PrefRow title={title} description={has ? "Saved in your keychain." : description}>
      <TextField className="pref-field" type="password" placeholder={has ? "••••••••••••" : placeholder} value={value} onChange={(e) => setValue(e.target.value)} aria-label={title} />
      {value ? (
        <Button
          onClick={async () => {
            await api.setSecret(name, value.trim());
            setValue("");
          }}
        >
          Save
        </Button>
      ) : (
        has && <Button onClick={() => api.setSecret(name, "")}>Remove</Button>
      )}
    </PrefRow>
  );
}



const size = (b: number) => (b < 1e6 ? `${Math.round(b / 1e3)} KB` : `${(b / 1e6).toFixed(1)} MB`);

function PrivacyPane({ view, set }: { view: SettingsView; set: <K extends keyof Settings>(k: K, v: Settings[K]) => void }) {
  const [cache, setCache] = useState<number | null>(null);
  useEffect(() => {
    api.cacheSize().then(setCache, () => setCache(null));
  }, []);
  const s = view.settings;
  return (
    <>
      <PrefGroup title="Online" footer={<>Tempo, key and waveforms are always worked out on this computer. No account, analytics or tracking. <button type="button" className="link" onClick={() => api.openHelp("privacy")}>What leaves your computer</button></>}>
        <PrefRow title="Look up details online" description="Find Info sends artist and title to Deezer and Apple Music, and to Spotify once you sign in. Playlist links go to Spotify or SoundCloud.">
          <Switch label="Look up details online" checked={s.online} onChange={(v) => set("online", v)} />
        </PrefRow>
        <PrefRow title="Check for updates" description="Asks GitHub for a new version when the app starts.">
          <Switch label="Check for updates" checked={s.checkUpdates} onChange={(v) => set("checkUpdates", v)} />
        </PrefRow>
      </PrefGroup>
      <PrefGroup title="Saved on this computer">
        <PrefRow title="Keys and passwords" description={view.secrets.length ? `${n(view.secrets.length, "key")} in your keychain.` : "None saved."}>
          <Button
            disabled={!view.secrets.length}
            onClick={async () => {
              if (!(await ask("The API keys and client secrets you saved are removed from your keychain. You can add them again later.", { title: "Remove all saved keys?", kind: "warning", okLabel: "Remove" }))) return;
              await api.forgetSecrets();
              toast("success", "Keys removed");
            }}
          >
            Remove All…
          </Button>
        </PrefRow>
        <PrefRow title="Cover and lookup cache" description={cache === null ? "Covers and results kept to save time." : cache ? `${size(cache)} of covers and results.` : "Empty."}>
          <Button
            disabled={!cache}
            onClick={async () => {
              const freed = await api.clearCache();
              setCache(0);
              toast("success", "Cache emptied", { detail: `${size(freed)} freed.` });
            }}
          >
            Empty Cache
          </Button>
        </PrefRow>
      </PrefGroup>
      <PrefGroup title="Your stick" footer="Each Apply first copies the stick’s library to PIONEER/DECKPREP/backup-…, and files are written under a temporary name before they replace the original.">
        <PrefRow title="Backups before every Apply" description="Always on.">
          <Icon name="check" />
        </PrefRow>
      </PrefGroup>
    </>
  );
}

const FIELDS: [string, string][] = [
  ["artist", "Artist"], ["title", "Title"], ["remixer", "Remixer"], ["album", "Album"], ["albumArtist", "Album Artist"],
  ["genre", "Genre"], ["label", "Label"], ["year", "Year"], ["track", "Track Number"], ["bpm", "BPM"], ["key", "Key"],
];
const FIELD_NAME = Object.fromEntries(FIELDS);
const EXAMPLE: Record<string, string> = { artist: "Genex", title: "Figura", remixer: "", album: "Figura EP", albumArtist: "Genex", genre: "Techno", label: "Ritmo", year: "2026", track: "01", bpm: "144", key: "6A" };

/** A naming pattern as chips: each field a chip you can remove, the text between them as typed. Click the field to edit it as text. */
function PatternField({ value, onChange, label, ext }: { value: string; onChange: (v: string) => void; label: string; ext?: string }) {
  const [editing, setEditing] = useState(false);
  const parts = value.split(/(\{[a-zA-Z]+\})/).filter(Boolean);
  const removeAt = (i: number) => onChange(parts.filter((_, j) => j !== i).join("").replace(/^\s*[-–/_.]\s*|\s*[-–/_.]\s*$/g, "").replace(/(\s*-\s*){2,}/g, " - "));
  const add = (k: string) => onChange(value + (value === "" || /[\s/]$/.test(value) ? "" : " - ") + `{${k}}`);
  const example = value.replace(/\{([a-zA-Z]+)\}/g, (_, k) => EXAMPLE[k] ?? "") + (ext ?? "");
  return (
    <span className="pattern">
      <span className="pattern__row">
        {editing ? (
          <TextField className="pref-field" autoFocus value={value} onChange={(e) => onChange(e.target.value)} onBlur={() => setEditing(false)} onKeyDown={(e) => e.key === "Enter" && setEditing(false)} aria-label={label} />
        ) : (
          <span className="pattern__field text-field" role="button" tabIndex={0} aria-label={`${label}: ${value}. Click to edit as text.`} onClick={() => setEditing(true)} onKeyDown={(e) => (e.key === "Enter" || e.key === " ") && setEditing(true)}>
            {parts.map((p, i) => {
              const m = /^\{([a-zA-Z]+)\}$/.exec(p);
              return m ? (
                <span key={i} className="pattern__chip">
                  {FIELD_NAME[m[1]] ?? m[1]}
                  <button type="button" className="pattern__remove" aria-label={`Remove ${FIELD_NAME[m[1]] ?? m[1]}`} onClick={(e) => { e.stopPropagation(); removeAt(i); }}>
                    <Icon name="close" small />
                  </button>
                </span>
              ) : (
                <span key={i} className="pattern__text">{p}</span>
              );
            })}
          </span>
        )}
        <Popup<string> className="pattern__add" label="Add a field" value="" options={[{ value: "", label: "Add Field", disabled: true }, ...FIELDS.map(([v, l]) => ({ value: v, label: l }))]} onChange={(v) => v && add(v)} />
      </span>
      <span className="pattern__example">For example: {example}</span>
    </span>
  );
}

/** Settings → SoundCloud: the user's profile, read from its public pages. */
/** What Deckprep shows: features, the track list's columns and the inspector's sections. */
function DisplayPane({ s, set }: { s: Settings; set: <K extends keyof Settings>(k: K, v: Settings[K]) => void }) {
  const shown = new Set<string>(s.columns?.length ? s.columns : DEFAULT_COLUMNS);
  const hidden = new Set(s.inspectorHidden ?? []);
  const toggleColumn = (key: string, on: boolean) => set("columns", COLUMN_CHOICES.map((c) => c.key).filter((k) => (k === key ? on : shown.has(k))));
  const toggleSection = (key: string, on: boolean) => set("inspectorHidden", on ? [...hidden].filter((k) => k !== key) : [...hidden, key]);
  return (
    <>
      <PrefGroup title="Features" footer="Turned off, a feature leaves the sidebar and the menus. What it made stays, and comes back when you turn it on.">
        <PrefRow title="Sets, gigs and smart crates" description="Plan sets in chapters, see mix points and build crates from rules.">
          <Switch label="Sets, gigs and smart crates" checked={s.planner ?? true} onChange={(v) => set("planner", v)} />
        </PrefRow>
        <PrefRow title="Also for Denon and Numark players" description="Writes an Engine DJ library next to rekordbox’s.">
          <Switch label="Also for Denon and Numark players" checked={s.engineLibrary} onChange={(v) => set("engineLibrary", v)} />
        </PrefRow>
      </PrefGroup>
      <PrefGroup title="Columns" footer="Right-click the list’s header to change them there too. Narrow windows drop some to keep titles readable.">
        <div className="pref-checks">
          {COLUMN_CHOICES.map((c) => (
            <Toggle key={c.key} checked={shown.has(c.key)} onChange={(v) => toggleColumn(c.key, v)}>
              {c.name}
            </Toggle>
          ))}
        </div>
      </PrefGroup>
      <PrefGroup title="Track Details" footer="The sections the inspector shows for a track. Title and artist always show.">
        <div className="pref-checks">
          {INSPECTOR_SECTIONS.map((c) => (
            <Toggle key={c.key} checked={!hidden.has(c.key)} onChange={(v) => toggleSection(c.key, v)}>
              {c.name}
            </Toggle>
          ))}
        </div>
      </PrefGroup>
    </>
  );
}

function SoundcloudProfile({ value, onChange }: { value: string; onChange: (v: string) => void }) {
  const [busy, setBusy] = useState(false);
  const [result, setResult] = useState("");
  const lookUp = () => {
    setBusy(true);
    setResult("");
    api.soundcloudProfileLookup().then(
      (r) => {
        const line = `${n(r.sets, "set")}, ${n(r.songs, "song")}: ${n(r.matched, "file")} matched`;
        setResult(line);
        toast("success", `Looked up ${r.name}`, { detail: r.note ? `${line}. ${r.note}` : `${line}. Covers and details are ready to review.` });
      },
      (e) => toast("error", "Couldn’t look up SoundCloud", { detail: String(e) }),
    ).finally(() => setBusy(false));
  };
  return (
    <PrefGroup title="SoundCloud" footer="Reads your public sets and tracks from soundcloud.com, no account or app needed. With an online AI set up under AI (Claude, ChatGPT, Gemini, Mistral or OpenRouter), it also searches the web for sets the pages leave out.">
      <PrefRow title="Profile">
        <TextField className="pref-field" value={value} placeholder="soundcloud.com/yourname" onChange={(e) => onChange(e.target.value.trim())} aria-label="SoundCloud profile link" />
      </PrefRow>
      <PrefRow title="Covers and playlists" description={result || "Your sets become playlists, and matching files take their covers and details."}>
        <Button disabled={busy || !value} onClick={lookUp}>
          {busy ? "Looking Up…" : "Look Up SoundCloud"}
        </Button>
      </PrefRow>
    </PrefGroup>
  );
}

export function SettingsWindow({ initialPane, platform }: { initialPane: Pane; platform: string }) {
  const [view, setView] = useState<SettingsView | null>(null);
  const [pane, setPane] = useState<Pane>(initialPane);
  const body = useRef<HTMLDivElement>(null);
  const mac = platform === "macos";

  useEffect(() => {
    api.getSettings().then(setView);
    const un = [onSettingsChanged(setView), onSettingsPane((p) => setPane(p as Pane))];
    return () => un.forEach((p) => p.then((f) => f()));
  }, []);

  useEffect(() => {
    const theme = view?.settings.theme ?? "system";
    if (theme === "system") delete document.documentElement.dataset.theme;
    else document.documentElement.dataset.theme = theme;
  }, [view?.settings.theme]);
  useEffect(() => {
    document.documentElement.dataset.accent = view?.settings.accent || "system";
  }, [view?.settings.accent]);

  // The window is titled after its pane; on macOS it also grows or shrinks to fit it.
  const label = PANES.find((p) => p.id === pane)?.label ?? "Settings";
  useLayoutEffect(() => {
    const w = getCurrentWindow();
    w.setTitle(mac ? label : `Settings`).catch(() => {});
    if (!mac || !body.current) return;
    const el = body.current;
    const fit = () => {
      const header = document.querySelector(".prefs__toolbar")?.getBoundingClientRect().height ?? 0;
      const h = Math.min(Math.ceil(header + el.scrollHeight), Math.round(window.screen.availHeight * 0.85));
      w.setSize(new LogicalSize(window.innerWidth, h)).catch(() => {});
    };
    fit();
    const ro = new ResizeObserver(fit);
    ro.observe(el.firstElementChild ?? el);
    return () => ro.disconnect();
  }, [pane, mac, label, view !== null]);

  if (!view) return <div className="prefs" />;
  const s = view.settings;
  const set = <K extends keyof Settings>(k: K, v: Settings[K]) => {
    const next = { ...s, [k]: v };
    setView({ ...view, settings: next });
    api.saveSettings(next).catch(console.error);
  };
  const out = s.output;
  const setOut = (patch: Partial<Settings["output"]>) => set("output", { ...out, ...patch });
  const has = (n: SecretName) => view.secrets.includes(n);
  const connect = (which: "openrouter" | "local" | "chatgpt") =>
    api.connectAi(which).then(
      (p) =>
        p === "openai"
          ? toast("success", "You’re using your ChatGPT plan", { detail: "Fix Names counts toward its usage limits. Set a limit for Deckprep at chatgpt.com/settings/usage." })
          : toast("success", `Connected to ${p === "openrouter" ? "OpenRouter" : p === "ollama" ? "Ollama" : "LM Studio"}`, { detail: "Fix Names uses it now." }),
      (e) => toast("error", "Not connected", { detail: String(e) }),
    );
  const chooseDestination = async () => {
    const dir = await open({ directory: true, title: "Choose where to save" });
    if (typeof dir === "string") set("destination", dir);
  };

  const nav = (
    <nav className="prefs__nav" aria-label="Settings">
      {PANES.map((p) => (
        <button key={p.id} type="button" className={pane === p.id ? "prefs__tab prefs__tab--active" : "prefs__tab"} aria-current={pane === p.id ? "page" : undefined} onClick={() => setPane(p.id)}>
          <Icon name={p.icon} />
          <span>{p.label}</span>
        </button>
      ))}
    </nav>
  );

  return (
    <div className="prefs">
      <Toasts />
      <header className="prefs__toolbar" data-tauri-drag-region>
        {mac && (
          <h1 className="prefs__title" data-tauri-drag-region>
            {label}
          </h1>
        )}
        {platform !== "windows" && nav}
      </header>
      {platform === "windows" && nav}
      <div className="prefs__body" ref={body}>
        <div className="prefs__page">
          {platform === "windows" && <h1 className="prefs__page-title">{label}</h1>}

          {pane === "general" && (
            <>
              <PrefGroup title="Saving">
                <PrefRow title="Save changes to" description={s.destination ?? "The stick or folder that’s open. Its library is backed up first."}>
                  <Popup
                    label="Save changes to"
                    value={s.destination ? "folder" : "inplace"}
                    options={[
                      { value: "inplace", label: "Open stick or folder" },
                      { value: "folder", label: "Another folder…" },
                    ]}
                    onChange={(v) => (v === "inplace" ? set("destination", null) : chooseDestination())}
                  />
                </PrefRow>
                {s.destination && (
                  <PrefRow title="Folders" description="How files are laid out in the other folder.">
                    <Popup
                      label="Folders"
                      value={s.layout}
                      options={[
                        { value: "keepFolders", label: "As they are" },
                        { value: "artistAlbum", label: "Artist / Album" },
                        { value: "custom", label: "Custom" },
                      ]}
                      onChange={(v) => set("layout", v)}
                    />
                  </PrefRow>
                )}
                {s.destination && s.layout === "custom" && (
                  <PrefRow title="Folder pattern">
                    <PatternField value={s.folderPattern} onChange={(v) => set("folderPattern", v)} label="Folder pattern" />
                  </PrefRow>
                )}
                <PrefRow title="Playlists from folders" description="One playlist per top-level folder, to browse on the player.">
                  <Switch label="Playlists from folders" checked={s.folderPlaylists} onChange={(v) => set("folderPlaylists", v)} />
                </PrefRow>
                <PrefRow title="Set rekordbox’s newer library aside" description="Newer players read exportLibrary.db first. Moving it into the backup makes them read this app’s library.">
                  <Switch label="Set rekordbox’s newer library aside" checked={s.retireOneLibrary} onChange={(v) => set("retireOneLibrary", v)} />
                </PrefRow>
                <PrefRow title="Also for Denon and Numark players" description="Writes an Engine DJ library next to rekordbox’s, for players such as the SC6000 and Prime 4. Made for Engine DJ 4; Denon doesn’t support libraries from other apps.">
                  <Switch label="Also for Denon and Numark players" checked={s.engineLibrary} onChange={(v) => set("engineLibrary", v)} />
                </PrefRow>
              </PrefGroup>
              <PrefGroup title="Naming">
                <PrefRow title="Rename files after their tags" description="Files without a title keep their name.">
                  <Switch label="Rename files after their tags" checked={s.rename} onChange={(v) => set("rename", v)} />
                </PrefRow>
                {s.rename && (
                  <PrefRow title="File name">
                    <PatternField value={s.filePattern} onChange={(v) => set("filePattern", v)} label="File name pattern" ext=".mp3" />
                  </PrefRow>
                )}
              </PrefGroup>
              <PrefGroup title="Tags">
                <PrefRow title="Write tags into files" description="Title, artist, album, BPM, key and the rest, in the file itself.">
                  <Switch label="Write tags into files" checked={s.writeTags} onChange={(v) => set("writeTags", v)} />
                </PrefRow>
                <PrefRow title="Embed covers">
                  <Switch label="Embed covers" checked={s.embedArtwork} onChange={(v) => set("embedArtwork", v)} />
                </PrefRow>
                <PrefRow title="Key notation">
                  <Popup
                    label="Key notation"
                    value={s.keyNotation}
                    options={[
                      { value: "camelot", label: "Camelot (8A)" },
                      { value: "musical", label: "Musical (Am)" },
                    ]}
                    onChange={(v) => set("keyNotation", v)}
                  />
                </PrefRow>
              </PrefGroup>
              <PrefGroup title="Appearance">
                {platform === "macos" && (
                  <PrefRow title="Liquid Glass" description={view.glassSupported || !s.glass ? "Glass behind the sidebar and toolbar. Turn it off for the classic look." : "Needs macOS 26 or later."}>
                    <Switch label="Liquid Glass" checked={s.glass} disabled={!view.glassSupported && !s.glass} onChange={(v) => set("glass", v)} />
                  </PrefRow>
                )}
                <PrefRow title="Theme">
                  <Popup
                    label="Theme"
                    value={s.theme}
                    options={[
                      { value: "system", label: "System" },
                      { value: "light", label: "Light" },
                      { value: "dark", label: "Dark" },
                    ]}
                    onChange={(v) => set("theme", v)}
                  />
                </PrefRow>
                <PrefRow title="Accent color">
                  <ColorDots
                    label="Accent color"
                    value={s.accent || "system"}
                    options={[{ value: "system", label: "System", color: "var(--accent-system)" }, ...ACCENTS.map((a) => ({ value: a.id, label: a.name, color: a.color }))]}
                    onChange={(v) => set("accent", v)}
                  />
                </PrefRow>
              </PrefGroup>
            </>
          )}

          {pane === "display" && <DisplayPane s={s} set={set} />}

          {pane === "output" && (
            <PrefGroup title="One format for every file" footer="Converted files get their tags and cover again. On the open stick, the converted file replaces the original.">
              <PrefRow title="Format" description={FORMAT_HINT[out.format]}>
                <Popup
                  label="Format"
                  value={out.format}
                  options={[
                    { value: "keep", label: "Keep each file’s" },
                    { value: "flac", label: "FLAC" },
                    { value: "aiff", label: "AIFF" },
                    { value: "wav", label: "WAV" },
                    { value: "mp3", label: "MP3" },
                  ]}
                  onChange={(v) => setOut({ format: v })}
                />
              </PrefRow>
              {out.format === "mp3" ? (
                <PrefRow title="Quality">
                  <Popup
                    label="Quality"
                    value={out.mp3}
                    options={[
                      { value: "cbr320", label: "320 kbps" },
                      { value: "cbr256", label: "256 kbps" },
                      { value: "cbr192", label: "192 kbps" },
                      { value: "v0", label: "V0 (about 245 kbps)" },
                      { value: "v2", label: "V2 (about 190 kbps)" },
                    ]}
                    onChange={(v) => setOut({ mp3: v })}
                  />
                </PrefRow>
              ) : (
                <PrefRow title="Bit depth" description={out.format === "keep" ? "Lossless files only." : undefined}>
                  <Popup
                    label="Bit depth"
                    value={String(out.bitDepth ?? "keep")}
                    options={[
                      { value: "keep", label: "Same as source" },
                      { value: "16", label: "16-bit" },
                      { value: "24", label: "24-bit" },
                    ]}
                    onChange={(v) => setOut({ bitDepth: v === "keep" ? null : Number(v) })}
                  />
                </PrefRow>
              )}
              <PrefRow title="Sample rate" description="Older players go up to 48 kHz; the CDJ-2000NXS2 and CDJ-3000 up to 96 kHz.">
                <Popup
                  label="Sample rate"
                  value={String(out.sampleRate ?? "keep")}
                  options={[
                    { value: "keep", label: "Same as source" },
                    { value: "44100", label: "44.1 kHz" },
                    { value: "48000", label: "48 kHz" },
                    ...(out.format === "mp3" ? [] : [{ value: "96000", label: "96 kHz" }]),
                  ]}
                  onChange={(v) => setOut({ sampleRate: v === "keep" ? null : Number(v) })}
                />
              </PrefRow>
              <PrefRow title="Also convert MP3 and AAC" description="They don’t sound better as FLAC or WAV, only bigger.">
                <Switch label="Also convert MP3 and AAC" checked={out.convertLossy} disabled={out.format === "keep"} onChange={(v) => setOut({ convertLossy: v })} />
              </PrefRow>
            </PrefGroup>
          )}

          {pane === "analysis" && (
            <PrefGroup title="Tempo">
              <PrefRow title="Lowest BPM" description="Slower results are doubled.">
                <TextField className="pref-field pref-field--number" inputMode="numeric" value={String(s.minBpm)} onChange={(e) => set("minBpm", Number(e.target.value) || s.minBpm)} aria-label="Lowest BPM" />
              </PrefRow>
              <PrefRow title="Highest BPM" description="Faster results are halved.">
                <TextField className="pref-field pref-field--number" inputMode="numeric" value={String(s.maxBpm)} onChange={(e) => set("maxBpm", Number(e.target.value) || s.maxBpm)} aria-label="Highest BPM" />
              </PrefRow>
              <PrefRow title="Round to whole BPM" description="127.98 becomes 128 when it’s that close, so grids don’t drift.">
                <Switch label="Round to whole BPM" checked={s.roundBpm} onChange={(v) => set("roundBpm", v)} />
              </PrefRow>
            </PrefGroup>
          )}

          {pane === "services" && (
            <>
              <PrefGroup title="Matching" footer="Deezer and Apple Music are searched without an account. Spotify is searched too once you sign in. Deezer playlists import without an account.">
                <PrefRow title="Fill in matches" description="A match this sure is filled in for you to review.">
                  <Popup
                    label="Fill in matches"
                    value={String(s.autoApplyScore)}
                    options={[
                      { value: "1.01", label: "Never" },
                      { value: "0.95", label: "95% sure" },
                      { value: "0.9", label: "90% sure" },
                      { value: "0.8", label: "80% sure" },
                    ]}
                    onChange={(v) => set("autoApplyScore", Number(v))}
                  />
                </PrefRow>
              </PrefGroup>
              <PrefGroup title="Spotify" footer="Public playlists of up to 100 tracks need no account. Sign in for longer and private ones.">
                <PrefRow title="Account" description={has("spotifyRefreshToken") ? "Signed in. The token is in your keychain." : "Opens Spotify in your browser."}>
                  {has("spotifyRefreshToken") ? (
                    <Button onClick={() => api.setSecret("spotifyRefreshToken", "")}>Sign Out</Button>
                  ) : (
                    <Button
                      onClick={() =>
                        api.connectSpotify().then(
                          () => toast("success", "Connected to Spotify", { detail: "Playlist links import through your account, private ones too." }),
                          (e) => toast("error", "Not connected", { detail: String(e) }),
                        )
                      }
                    >
                      Sign In with Spotify…
                    </Button>
                  )}
                </PrefRow>
              </PrefGroup>
              <SoundcloudProfile value={s.soundcloudProfile ?? ""} onChange={(v) => set("soundcloudProfile", v)} />
              {view.soundcloudSignIn ? (
                <PrefGroup title="SoundCloud Account" footer="Public playlists work without an account. Sign in for your private ones.">
                  <PrefRow title="Account" description={has("soundcloudRefreshToken") ? "Signed in. The token is in your keychain." : "Opens SoundCloud in your browser."}>
                    {has("soundcloudRefreshToken") ? (
                      <Button onClick={() => api.setSecret("soundcloudRefreshToken", "")}>Sign Out</Button>
                    ) : (
                      <Button
                        onClick={() =>
                          api.connectSoundCloud().then(
                            () => toast("success", "Connected to SoundCloud", { detail: "Playlist links import through your account, private ones too." }),
                            (e) => toast("error", "Not connected", { detail: String(e) }),
                          )
                        }
                      >
                        Sign In with SoundCloud…
                      </Button>
                    )}
                  </PrefRow>
                </PrefGroup>
              ) : (
                <PrefGroup title="SoundCloud App" footer="Optional, for private playlists. SoundCloud lets only Artist Pro subscribers register an app at soundcloud.com/you/apps; public sets and tracks work without one.">
                  <PrefRow title="Client ID">
                    <TextField className="pref-field" value={s.soundcloudClientId} onChange={(e) => set("soundcloudClientId", e.target.value.trim())} aria-label="SoundCloud client ID" />
                  </PrefRow>
                  <Secret name="soundcloudClientSecret" title="Client secret" has={has("soundcloudClientSecret")} />
                </PrefGroup>
              )}
            </>
          )}

          {pane === "ai" && (() => {
            const prov = AI.find((a) => a.id === s.aiProvider && (!a.only || a.only === platform)) ?? AI.find((a) => !a.only || a.only === platform)!;
            return (
              <PrefGroup title="AI for Fix Names" footer={`${prov.note} Optional: tempo, key and matching work without it. Fix Names sends file names and tags, never audio.`}>
                <PrefRow title="Provider">
                  <Popup
                    label="Provider"
                    value={prov.id}
                    options={AI.filter((a) => !a.only || a.only === platform).map((a) => ({ value: a.id, label: a.name }))}
                    onChange={(v) => {
                      const n = AI.find((a) => a.id === v)!;
                      const next = { ...s, aiProvider: n.id, aiModel: n.model, aiBaseUrl: n.url };
                      setView({ ...view, settings: next });
                      api.saveSettings(next).catch(console.error);
                    }}
                  />
                </PrefRow>
                {prov.oneClick && prov.secret ? (
                  <PrefRow title="Account" description={has(prov.secret) ? "Signed in. The key is in your keychain." : "Opens OpenRouter in your browser."}>
                    <Button onClick={() => connect("openrouter")}>{has(prov.secret) ? "Sign In Again…" : "Sign In with OpenRouter…"}</Button>
                  </PrefRow>
                ) : prov.id === "openai" ? (
                  <>
                    <PrefRow title="Account" description={has("chatgptLogin") ? "Using your ChatGPT plan." : "Use your ChatGPT Plus or Pro plan, or an API key below."}>
                      {has("chatgptLogin") ? (
                        <>
                          <Button onClick={() => openUrl("https://chatgpt.com/settings/usage")}>Manage Usage</Button>
                          <Button onClick={() => api.setSecret("chatgptLogin", "")}>Sign Out</Button>
                        </>
                      ) : (
                        <Button onClick={() => connect("chatgpt")}>Continue with ChatGPT…</Button>
                      )}
                    </PrefRow>
                    {!has("chatgptLogin") && prov.secret && <Secret name={prov.secret} title="API key" has={has(prov.secret)} placeholder={prov.placeholder} />}
                  </>
                ) : (
                  prov.secret && <Secret name={prov.secret} title="API key" has={has(prov.secret)} placeholder={prov.placeholder} />
                )}
                {(prov.id === "ollama" || prov.id === "lmstudio") && (
                  <PrefRow title="On this computer">
                    <Button onClick={() => connect("local")}>Find Running Server</Button>
                  </PrefRow>
                )}
                {prov.server && (
                  <PrefRow title="Server">
                    <TextField className="pref-field" value={s.aiBaseUrl} placeholder="http://localhost:8080/v1" onChange={(e) => set("aiBaseUrl", e.target.value.trim())} aria-label="Server" />
                  </PrefRow>
                )}
                <PrefRow title="Model">
                  <TextField className="pref-field" value={s.aiModel} placeholder={prov.model || "Model name"} onChange={(e) => set("aiModel", e.target.value.trim())} aria-label="Model" />
                </PrefRow>
                <PrefRow title="Connection">
                  <Button onClick={() => api.testAi().then((r) => toast("success", "The AI is connected", { detail: `It named a test file: ${r}` }), (e) => toast("error", "The AI didn’t answer", { detail: String(e) }))}>Test</Button>
                </PrefRow>
              </PrefGroup>
            );
          })()}

          {pane === "privacy" && <PrivacyPane view={view} set={set} />}

          {pane === "updates" && (
            <PrefGroup title="Updates" footer="New releases come from GitHub, signed, and install only when you say so.">
              <PrefRow title="Version">
                <Badge>{view.version}</Badge>
              </PrefRow>
              <PrefRow title="Check automatically" description="When the app starts.">
                <Switch label="Check automatically" checked={s.checkUpdates} onChange={(v) => set("checkUpdates", v)} />
              </PrefRow>
              <PrefRow title="Check now">
                <Button onClick={() => getCurrentWindow().emitTo("main", "check-updates")}>Check for Updates</Button>
              </PrefRow>
            </PrefGroup>
          )}
        </div>
      </div>
    </div>
  );
}
