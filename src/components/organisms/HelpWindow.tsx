// The Help window: short, task-first articles with a topic list and search.
import { useEffect, useMemo, useState, type ReactNode } from "react";
import { getVersion } from "@tauri-apps/api/app";
import { openUrl } from "@tauri-apps/plugin-opener";
import { api, onHelpTopic } from "../../api";
import { DONATE_URL, REPO } from "../../config";
import { AppIcon, Button, Credit, Icon, type IconName } from "../atoms";
import { SearchField } from "../molecules";


interface Topic {
  id: string;
  title: string;
  icon: IconName;
  /** Words people might search for that aren't in the text. */
  keywords: string;
  body: (mod: string) => ReactNode;
}

const Step = ({ n, children }: { n: number; children: ReactNode }) => (
  <li className="help__step">
    <span className="help__step-n">{n}</span>
    <div>{children}</div>
  </li>
);

const Kbd = ({ children }: { children: ReactNode }) => <kbd className="kbd">{children}</kbd>;

const TOPICS: Topic[] = [
  {
    id: "start",
    title: "Getting started",
    icon: "book",
    keywords: "begin first open usb stick apply",
    body: () => (
      <>
        <p className="help__lead">Deckprep gets a USB stick ready for Pioneer CDJ and XDJ players: tempo, beat grid, key, waveforms, tags and covers, all without rekordbox.</p>
        <ol className="help__steps">
          <Step n={1}>
            <strong>Open a stick or a folder.</strong> Pick a drive on the welcome screen, choose Open Folder, or drop a folder on the window.
          </Step>
          <Step n={2}>
            <strong>See what needs work.</strong> <em>Needs Processing</em> lists tracks the players can’t fully use yet. Tracks rekordbox already prepared stay as they are, cue points included.
          </Step>
          <Step n={3}>
            <strong>Fill in the gaps.</strong> Analyze finds the tempo, beat grid and key. Find Info suggests details and covers. Every suggestion appears next to the old value, so you can check it.
          </Step>
          <Step n={4}>
            <strong>Apply.</strong> Nothing is written until you press Apply. The stick’s library is backed up first, in <code>PIONEER/DECKPREP</code>.
          </Step>
        </ol>
      </>
    ),
  },
  {
    id: "statuses",
    title: "What the statuses mean",
    icon: "info",
    keywords: "ready new outdated pending problem dot colour",
    body: () => (
      <dl className="help__defs">
        <dt><span className="status-dot status-dot--green" /> Ready</dt>
        <dd>On the stick with everything the players need.</dd>
        <dt><span className="status-dot status-dot--blue" /> Needs processing</dt>
        <dd>New, changed since the last export, or missing analysis. Apply will prepare it.</dd>
        <dt><span className="status-dot status-dot--orange" /> Changes to write</dt>
        <dd>You or Deckprep changed its details. Changed values are shown in orange until you apply them.</dd>
        <dt><span className="status-dot status-dot--red" /> Needs a look</dt>
        <dd>Couldn’t be read, has a wrong file extension, or is missing a title or artist.</dd>
      </dl>
    ),
  },
  {
    id: "players",
    title: "Which players are supported",
    icon: "disc",
    keywords: "cdj xdj 2000 nxs2 3000 compatibility firmware",
    body: () => (
      <>
        <table className="help__table">
          <thead>
            <tr><th /><th>CDJ-2000NXS and older</th><th>CDJ-2000NXS2, CDJ-3000, XDJ-1000MK2 and newer</th></tr>
          </thead>
          <tbody>
            <tr><th>MP3, AAC, WAV, AIFF</th><td>Yes</td><td>Yes</td></tr>
            <tr><th>FLAC, ALAC</th><td>No</td><td>Yes</td></tr>
            <tr><th>Sample rate</th><td>Up to 48 kHz</td><td>Up to 96 kHz</td></tr>
          </tbody>
        </table>
        <p>Tracks get tempo, beat grid, key and the preview, detail and colour waveforms. New tracks also get the CDJ-3000’s 3-band waveform (bass, mids and highs), which the inspector shows with the hot cues.</p>
        <p>Format the stick as FAT32 or exFAT. HFS+ works on most players too.</p>
      </>
    ),
  },
  {
    id: "formats",
    title: "One format for every file",
    icon: "doc",
    keywords: "convert flac wav aiff mp3 bit depth sample rate",
    body: (mod) => (
      <>
        <p>In Settings → File Format (<Kbd>{mod},</Kbd>) you can turn every track into the same format, bit depth and sample rate. Converted files get their tags and cover again.</p>
        <ul>
          <li><strong>AIFF</strong> plays on every player and keeps tags well. A safe choice.</li>
          <li><strong>FLAC</strong> is half the size, for newer players only.</li>
          <li><strong>MP3</strong> is smallest, with some loss.</li>
        </ul>
        <p>MP3 and AAC files are left alone unless you ask: converting them makes them bigger, not better.</p>
      </>
    ),
  },
  {
    id: "playlists",
    title: "Importing playlists",
    icon: "spotify",
    keywords: "spotify soundcloud link match cover",
    body: () => (
      <>
        <p>Paste a Spotify or SoundCloud playlist link to match your files to the right releases and covers. The playlist then appears on the stick too.</p>
        <p><strong>Spotify:</strong> public playlists of up to 100 tracks need no account. For longer ones, add your own app from developer.spotify.com in Settings → Services.</p>
        <p><strong>SoundCloud:</strong> needs your own app from soundcloud.com/you/apps, because SoundCloud doesn’t offer access without one.</p>
      </>
    ),
  },
  {
    id: "shortcuts",
    title: "Keyboard shortcuts",
    icon: "keyboard",
    keywords: "keys hotkeys shortcut",
    body: (mod) => (
      <dl className="help__shortcuts">
        <dt><Kbd>{mod}O</Kbd></dt><dd>Open a folder</dd>
        <dt><Kbd>{mod}I</Kbd></dt><dd>Import a playlist</dd>
        <dt><Kbd>{mod}S</Kbd></dt><dd>Apply changes</dd>
        <dt><Kbd>{mod}A</Kbd></dt><dd>Select all tracks</dd>
        <dt><Kbd>↑</Kbd> <Kbd>↓</Kbd></dt><dd>Move through tracks; hold Shift to select</dd>
        <dt><Kbd>{mod},</Kbd></dt><dd>Settings</dd>
        <dt><Kbd>{mod}?</Kbd></dt><dd>This help</dd>
      </dl>
    ),
  },
  {
    id: "privacy",
    title: "Privacy & security",
    icon: "shield",
    keywords: "data tracking analytics keys keychain network upload",
    body: () => (
      <>
        <p className="help__lead">Your music stays on your computer. Deckprep has no account, no analytics and no tracking.</p>
        <h3>What leaves your computer, and only when you ask</h3>
        <ul>
          <li><strong>Find Info</strong> sends an artist and title to Deezer and Apple Music to look up details and covers.</li>
          <li><strong>Importing a playlist</strong> sends its link to Spotify or SoundCloud.</li>
          <li><strong>Fix Names</strong> sends file names and tags, never audio, to Anthropic with your own API key.</li>
          <li><strong>Updates</strong>: the app asks GitHub whether there’s a new version.</li>
        </ul>
        <p>Turn off online lookups or update checks in Settings → Privacy. Analysis of tempo, key and waveforms always happens on your computer.</p>
        <h3>Keys and passwords</h3>
        <p>API keys are kept in your system’s keychain (Keychain on macOS, Credential Manager on Windows, Secret Service on Linux), never in a plain file, and the interface never reads them back.</p>
        <h3>Your stick</h3>
        <p>Before each Apply, the stick’s library is copied to <code>PIONEER/DECKPREP/backup-…</code>. Files are written to a temporary name first and only then replace the original, so a pulled stick doesn’t leave a broken library.</p>
        <h3>Updates</h3>
        <p>Updates are signed. The app checks the signature and refuses an update that doesn’t match.</p>
      </>
    ),
  },
  {
    id: "trouble",
    title: "Troubleshooting",
    icon: "help",
    keywords: "problem error not showing restore backup flac aac broken",
    body: () => (
      <>
        <h3>A track shows as “wrong extension”</h3>
        <p>Some downloads are AAC files named <code>.flac</code>. Players refuse them. Apply renames them to <code>.m4a</code>.</p>
        <h3>The player doesn’t show my changes</h3>
        <p>Newer players read rekordbox’s <code>exportLibrary.db</code> first. Leave “Set rekordbox’s newer library aside” on in Settings → General.</p>
        <h3>Going back</h3>
        <p>Copy the files from the newest <code>PIONEER/DECKPREP/backup-…</code> folder back into <code>PIONEER/rekordbox</code>.</p>
        <h3>Something else</h3>
        <p>Please report it on GitHub with the player model and firmware.</p>
      </>
    ),
  },
];

function About({ version }: { version: string }) {
  return (
    <div className="help__about">
      <AppIcon size={96} className="help__about-icon" />
      <h1>Deckprep</h1>
      <p className="help__muted">Version {version}</p>
      <Credit place />
      <p className="help__muted">Open source under the MIT licence. Built on cdj-export and beatgrid (MIT), Symphonia, lofty, flacenc and LAME (LGPL). Pioneer, CDJ, XDJ and rekordbox are trademarks of AlphaTheta, Traktor of Native Instruments and Serato of Serato Limited; none of them has anything to do with this app.</p>
      <div className="help__about-donate">
        <p>Deckprep is free and has no ads. If it saves you time before a gig, a donation helps keep it going.</p>
        <Button variant="primary" icon="heart" onClick={() => openUrl(DONATE_URL)}>
          Donate with PayPal
        </Button>
      </div>
      <div className="help__about-actions">
        <Button icon="link" onClick={() => openUrl(REPO)}>Source Code</Button>
        <Button icon="alert" onClick={() => openUrl(`${REPO}/issues/new`)}>Report a Problem</Button>
      </div>
    </div>
  );
}

export function HelpWindow({ initialTopic, platform }: { initialTopic: string; platform: string }) {
  const [topic, setTopic] = useState(initialTopic);
  const [query, setQuery] = useState("");
  const [version, setVersion] = useState("");
  const mod = platform === "macos" ? "⌘" : "Ctrl+";
  useEffect(() => {
    getVersion().then(setVersion, () => setVersion("0.1.0"));
    api.getSettings().then((v) => {
      if (v.settings.theme !== "system") document.documentElement.dataset.theme = v.settings.theme;
    });
    const un = onHelpTopic(setTopic);
    return () => {
      un.then((f) => f());
    };
  }, []);
  const shown = useMemo(() => {
    const q = query.trim().toLowerCase();
    return q ? TOPICS.filter((t) => `${t.title} ${t.keywords}`.toLowerCase().includes(q)) : TOPICS;
  }, [query]);
  const current = TOPICS.find((t) => t.id === topic);

  return (
    <div className="help">
      <nav className="help__nav" aria-label="Help topics">
        <div className="help__drag" data-tauri-drag-region />
        <SearchField value={query} onChange={setQuery} placeholder="Search help" />
        <ul className="sidebar__list">
          {shown.map((t) => (
            <li key={t.id}>
              <button type="button" className={t.id === topic ? "sidebar__item sidebar__item--active" : "sidebar__item"} onClick={() => setTopic(t.id)}>
                <span className="sidebar__icon"><Icon name={t.icon} /></span>
                <span className="sidebar__label">{t.title}</span>
              </button>
            </li>
          ))}
          {shown.length === 0 && <li className="sidebar__empty">No topics match.</li>}
          <li>
            <button type="button" className={topic === "about" ? "sidebar__item sidebar__item--active" : "sidebar__item"} onClick={() => setTopic("about")}>
              <span className="sidebar__icon"><Icon name="music" /></span>
              <span className="sidebar__label">About Deckprep</span>
            </button>
          </li>
        </ul>
      </nav>
      <main className="help__main">
        <div className="help__drag help__drag--main" data-tauri-drag-region />
        <article className="help__article" key={topic}>
          {topic === "about" || !current ? (
            <About version={version} />
          ) : (
            <>
              <h1>{current.title}</h1>
              {current.body(mod)}
              {current.id === "privacy" && (
                <p>
                  <Button onClick={() => api.openSettings("privacy")}>Privacy Settings…</Button>
                </p>
              )}
            </>
          )}
        </article>
      </main>
    </div>
  );
}


