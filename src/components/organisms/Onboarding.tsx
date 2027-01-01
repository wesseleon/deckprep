import type React from "react";
// First-run tour: what Deckprep does, the services it can use, and an AI for Fix Names.
// A sheet over the welcome window. Everything here is also in Settings; nothing is required.
import { useEffect, useRef, useState, type ReactNode } from "react";
import { api, type SettingsView } from "../../api";
import { AI, shortName } from "../../ai";
import { AppIcon, Badge, BrandMark, Button, Icon, Switch, TextField, type IconName } from "../atoms";

export const ONBOARDED_KEY = "onboarded";

type Step = "welcome" | "features" | "services" | "ai" | "done";
const STEPS: Step[] = ["welcome", "features", "services", "ai", "done"];

const FEATURES: { icon: IconName; tone: "orange" | "pink" | "purple" | "lime"; title: string; text: string }[] = [
  {
    icon: "tag",
    tone: "orange",
    title: "Tags and covers",
    text: "Finds the right title, artist, album and cover for every track, and writes them into the file.",
  },
  {
    icon: "metronome",
    tone: "pink",
    title: "Tempo and key",
    text: "Measures BPM and key on this computer, in Camelot or musical notation.",
  },
  {
    icon: "list",
    tone: "purple",
    title: "Playlists",
    text: "Brings in playlists from Spotify, SoundCloud and Deezer, matched to the music you have.",
  },
  {
    icon: "drive",
    tone: "lime",
    title: "Ready for the CDJs",
    text: "Writes the library Pioneer players read, with a backup first. No rekordbox needed.",
  },
];

function Row({ mark, title, detail, children }: { mark: ReactNode; title: string; detail: ReactNode; children?: ReactNode }) {
  return (
    <div className="onboard-row">
      {mark}
      <div className="onboard-row__text">
        <span className="onboard-row__title">{title}</span>
        <span className="onboard-row__detail">{detail}</span>
      </div>
      {children && <div className="onboard-row__control">{children}</div>}
    </div>
  );
}

const Ready = ({ children = "Ready" }: { children?: ReactNode }) => (
  <Badge tone="green">
    <Icon name="check" small /> {children}
  </Badge>
);

export function Onboarding({ view, platform, onDone }: { view: SettingsView | null; platform: string; onDone: () => void }) {
  const [step, setStep] = useState<Step>("welcome");
  const [key, setKey] = useState("");
  const [testing, setTesting] = useState(false);
  const [result, setResult] = useState<{ ok: boolean; text: string } | null>(null);
  const ref = useRef<HTMLDialogElement>(null);
  const i = STEPS.indexOf(step);
  // Changes show at once; the saved settings come back through settings-changed.
  const [patch, setPatch] = useState<Partial<NonNullable<SettingsView["settings"]>>>({});
  const s = view ? { ...view.settings, ...patch } : undefined;
  const has = (n: string) => !!view?.secrets.includes(n as never);
  const providers = AI.filter((a) => (!a.only || a.only === platform) && a.id !== "custom" && a.id !== "omlx");
  const prov = AI.find((a) => a.id === s?.aiProvider && (!a.only || a.only === platform));
  const mac = platform === "macos";

  useEffect(() => {
    const d = ref.current;
    if (d && !d.open) d.showModal();
    return () => d?.close();
  }, []);
  useEffect(() => {
    setKey("");
    setResult(null);
  }, [s?.aiProvider]);

  const save = (p: Partial<NonNullable<typeof s>>) => {
    if (!s) return;
    setPatch((old) => ({ ...old, ...p }));
    api.saveSettings({ ...s, ...p }).catch(console.error);
  };
  const finish = () => {
    localStorage.setItem(ONBOARDED_KEY, "1");
    onDone();
  };
  const next = () => (i < STEPS.length - 1 ? setStep(STEPS[i + 1]) : finish());

  const runTest = async () => {
    setTesting(true);
    setResult(null);
    try {
      const r = await api.testAi();
      setResult({ ok: true, text: `Connected. It named a test file “${r}”.` });
    } catch (e) {
      setResult({ ok: false, text: `No answer: ${String(e)}` });
    } finally {
      setTesting(false);
    }
  };

  const spotify = !!s?.spotifyClientId && has("spotifyClientSecret");
  const soundcloud = !!s?.soundcloudClientId && has("soundcloudClientSecret");
  const aiReady = !!prov && (!prov.secret || has(prov.secret) || prov.server);
  const testButton = prov && (
    <Button disabled={testing || (!!prov.secret && !has(prov.secret) && !prov.server)} onClick={runTest}>
      {testing ? "Testing…" : "Test"}
    </Button>
  );

  return (
    <dialog
      ref={ref}
      className="dialog onboard"
      aria-labelledby="onboard-title"
      onCancel={(e) => {
        e.preventDefault();
        finish();
      }}
    >
      <div className="onboard__body" key={step}>
        {step === "welcome" && (
          <>
            <header className="onboard__hero">
              <AppIcon size={88} />
              <h2 id="onboard-title">Welcome to Deckprep</h2>
              <p>Get tracks ready for the CDJs in a few clicks.</p>
            </header>
            <ul className="onboard__features">
              {FEATURES.map((f, n) => (
                <li key={f.title} style={{ "--i": n } as React.CSSProperties}>
                  <span className="onboard__feature-icon">
                    <Icon name={f.icon} />
                  </span>
                  <div>
                    <strong>{f.title}</strong>
                    <span>{f.text}</span>
                  </div>
                </li>
              ))}
            </ul>
          </>
        )}

        {step === "features" && (
          <>
            <header className="onboard__head">
              <h2 id="onboard-title">Choose what you use</h2>
              <p>Turn on what fits how you play. Tempo, key and the Pioneer library are always there.</p>
            </header>
            <div className="onboard__group">
              <Row mark={<BrandMark icon="tag" />} title="Write tags into files" detail="Title, artist, BPM, key and covers go into the files, so every app and player sees them.">
                <Switch label="Write tags into files" checked={!!s?.writeTags} onChange={(v) => save({ writeTags: v })} />
              </Row>
              <Row mark={<BrandMark icon="edit" />} title="Rename files after their tags" detail="“01_track_final.mp3” becomes “Artist - Title.mp3”. Files without a title keep their name.">
                <Switch label="Rename files after their tags" checked={!!s?.rename} onChange={(v) => save({ rename: v })} />
              </Row>
              <Row mark={<BrandMark icon="drive" />} title="Also for Denon and Numark players" detail="Writes an Engine DJ library next to rekordbox’s, for the SC6000, Prime 4 and others.">
                <Switch label="Also for Denon and Numark players" checked={!!s?.engineLibrary} onChange={(v) => save({ engineLibrary: v })} />
              </Row>
              <Row mark={<BrandMark icon="set" />} title="Sets, gigs and smart crates" detail="Plan a night in chapters, see mix points between tracks and build crates from rules.">
                <Switch label="Sets, gigs and smart crates" checked={s?.planner !== false} onChange={(v) => save({ planner: v })} />
              </Row>
            </div>
            <p className="onboard__note">All of these are in Settings too.</p>
          </>
        )}

        {step === "services" && (
          <>
            <header className="onboard__head">
              <h2 id="onboard-title">Connect your services</h2>
              <p>Deckprep looks up missing details and brings in playlists. Two services work right away; the others need an app of your own.</p>
            </header>
            <div className="onboard__group">
              <Row mark={<BrandMark brand="globe" icon="globe" />} title="Look up details online" detail="Sends artist and title, never audio. Tempo and key are always worked out here.">
                <Switch label="Look up details online" checked={!!s?.online} onChange={(v) => save({ online: v })} />
              </Row>
            </div>
            <div className={s?.online ? "onboard__group" : "onboard__group onboard__group--off"}>
              <Row mark={<BrandMark brand="deezer" />} title="Deezer" detail="Matches, covers and playlists. No account needed.">
                <Ready />
              </Row>
              <Row mark={<BrandMark brand="applemusic" />} title="Apple Music" detail="Matches and covers. No account needed.">
                <Ready />
              </Row>
              <Row mark={<BrandMark brand="spotify" />} title="Spotify" detail={spotify ? "Playlists of any length." : "Public playlists up to 100 tracks work now. Add your own app for longer ones."}>
                {spotify ? <Ready>Connected</Ready> : <Button onClick={() => api.openSettings("services")}>Add App…</Button>}
              </Row>
              <Row mark={<BrandMark brand="soundcloud" />} title="SoundCloud" detail={soundcloud ? "Playlists and sets, private ones too." : "Public sets and tracks work now. Your own app, for private sets, needs SoundCloud Artist Pro."}>
                {soundcloud ? <Ready>Connected</Ready> : <Ready />}
              </Row>
              <Row mark={<BrandMark brand="soundcloud" />} title="Your SoundCloud profile" detail="Optional. Your sets become playlists, and matching files take their covers.">
                <TextField className="onboard__field" value={s?.soundcloudProfile ?? ""} placeholder="soundcloud.com/yourname" aria-label="Your SoundCloud profile" onChange={(e) => save({ soundcloudProfile: e.target.value.trim() })} />
              </Row>
            </div>
          </>
        )}

        {step === "ai" && (
          <>
            <header className="onboard__head">
              <h2 id="onboard-title">Choose an AI for Fix Names</h2>
              <p>Optional. Fix Names cleans up messy file names like “01_artist-title_FINAL(1)”. It sends names and tags, never audio.</p>
            </header>
            <div className="onboard__providers" role="radiogroup" aria-label="AI">
              {providers.map((a) => (
                <button
                  key={a.id}
                  type="button"
                  role="radio"
                  aria-checked={prov?.id === a.id}
                  className={prov?.id === a.id ? "provider provider--on" : "provider"}
                  onClick={() =>
                    save({
                      aiProvider: a.id,
                      aiModel: a.model,
                      aiBaseUrl: a.url,
                    })
                  }
                >
                  <BrandMark brand={a.id === "apple" ? "apple-ai" : a.brand} icon={a.id === "apple" ? "sparkle" : a.local ? "drive" : "sparkle"} large />
                  <span className="provider__name">{shortName(a.name)}</span>
                  <span className="provider__kind">{a.local ? (mac ? "On this Mac" : "On this computer") : "API key"}</span>
                </button>
              ))}
            </div>
            {prov && (
              <div className="onboard__group">
                <p className="onboard__provider-note">{prov.note}</p>
                {prov.secret && (
                  <div className="onboard__key">
                    <TextField
                      type="password"
                      aria-label={`${shortName(prov.name)} API key`}
                      placeholder={has(prov.secret) ? "Saved in your keychain" : (prov.placeholder ?? "API key")}
                      value={key}
                      onChange={(e) => setKey(e.target.value)}
                    />
                    <Button
                      disabled={!key.trim()}
                      onClick={async () => {
                        await api.setSecret(prov.secret!, key.trim());
                        setKey("");
                      }}
                    >
                      Save
                    </Button>
                    {testButton}
                  </div>
                )}
                {(result || !prov.secret || has(prov.secret)) && (
                  <div className="onboard__test">
                    <span className={result ? (result.ok ? "onboard__result onboard__result--ok" : "onboard__result onboard__result--bad") : "onboard__note"} role="status">
                      {result ? (
                        <>
                          <Icon name={result.ok ? "check" : "warning"} small /> {result.text}
                        </>
                      ) : prov.secret && has(prov.secret) ? (
                        "Key saved in your keychain."
                      ) : null}
                    </span>
                    {!prov.secret && testButton}
                  </div>
                )}
              </div>
            )}
          </>
        )}

        {step === "done" && (
          <>
            <header className="onboard__hero">
              <span className="onboard__done-icon">
                <Icon name="check" />
              </span>
              <h2 id="onboard-title">You’re ready</h2>
              <p>Plug in a USB stick or open a folder of music to start.</p>
            </header>
            <div className="onboard__group">
              <Row mark={<BrandMark brand="globe" icon="globe" />} title="Online lookups" detail={s?.online ? "Deezer and Apple Music" : "Off. Only the tags already in your files are used."} />
              <Row
                mark={<BrandMark icon="drive" />}
                title="On the stick"
                detail={["Pioneer library", s?.engineLibrary && "Engine DJ library", s?.writeTags && "tags in the files", s?.rename && "files renamed"].filter(Boolean).join(", ")}
              />
              <Row
                mark={<BrandMark brand="spotify" />}
                title="Playlists"
                detail={["Deezer", spotify ? "Spotify" : "Spotify (up to 100 tracks)", "SoundCloud"].filter(Boolean).join(", ")}
              />
              <Row
                mark={<BrandMark brand={!aiReady ? undefined : prov?.id === "apple" ? "apple-ai" : prov?.brand} icon="sparkle" />}
                title="Fix Names"
                detail={prov && aiReady ? shortName(prov.name) : "No AI yet. Everything else works without one."}
              />
            </div>
            <p className="onboard__note">You can change all of this in Settings{mac ? " (⌘,)" : ""}.</p>
          </>
        )}
      </div>

      <footer className="onboard__footer">
        <div className="onboard__dots" aria-label={`Step ${i + 1} of ${STEPS.length}`}>
          {STEPS.map((x, j) => (
            <span key={x} className={j === i ? "onboard__dot onboard__dot--on" : "onboard__dot"} />
          ))}
        </div>
        <div className="onboard__actions">
          {i > 0 && i < STEPS.length - 1 && (
            <Button large variant="plain" onClick={() => setStep(STEPS[i - 1])}>
              Back
            </Button>
          )}
          {step === "welcome" && (
            <Button large variant="plain" onClick={finish}>
              Skip
            </Button>
          )}
          <Button large variant="primary" onClick={next}>
            {step === "done" ? "Get Started" : step === "ai" && !aiReady ? "Not Now" : "Continue"}
          </Button>
        </div>
      </footer>
    </dialog>
  );
}
