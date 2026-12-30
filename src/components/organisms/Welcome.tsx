import { useState } from "react";
import type { Volume } from "../../api";
import { api } from "../../api";
import { SourceRow } from "../molecules";
import { AppIcon, Credit, Icon } from "../atoms";
import { openUrl } from "@tauri-apps/plugin-opener";
import { DONATE_URL } from "../../config";

interface Props {
  volumes: Volume[];
  recent: string[];
  busy: boolean;
  error: string | null;
  platform: string;
  onOpen: (path: string) => void;
  onOpenFolder: () => void;
  onTour: () => void;
}

const base = (p: string) => p.split(/[\\/]/).filter(Boolean).pop() ?? p;

export function Welcome({ volumes, recent, busy, error, platform, onOpen, onOpenFolder, onTour }: Props) {
  const [opening, setOpening] = useState<string | null>(null);
  const open = (p: string) => {
    setOpening(p);
    onOpen(p);
  };
  const mounted = new Set(volumes.map((v) => v.path));
  const recentShown = recent.filter((r) => !mounted.has(r)).slice(0, 4);
  return (
    <div className="welcome" data-tauri-drag-region>
      <div className="welcome__inner">
        <header className="welcome__hero" data-tauri-drag-region>
          <AppIcon size={96} className="welcome__icon" />
          <h1>Deckprep</h1>
          <p>Get a USB stick ready for the CDJs. No rekordbox needed.</p>
        </header>

        <section className="welcome__group" aria-label="Open">
          <h2>Open</h2>
          <div className="group">
            {volumes.map((v) => (
              <SourceRow key={v.path} icon="drive" title={v.name} detail={v.hasExport ? "rekordbox stick" : "Drive"} busy={busy && opening === v.path} disabled={busy} onClick={() => open(v.path)} />
            ))}
            <SourceRow
              icon="folder"
              title="Open Folder…"
              hint={platform === "macos" ? "⌘O" : "Ctrl+O"}
              busy={busy && opening === null}
              disabled={busy}
              onClick={() => {
                setOpening(null);
                onOpenFolder();
              }}
            />
          </div>
          {volumes.length === 0 && <p className="welcome__note">Plug in a USB stick and it shows up here.</p>}
        </section>

        {recentShown.length > 0 && (
          <section className="welcome__group" aria-label="Recent">
            <h2>Recent</h2>
            <div className="group">
              {recentShown.map((r) => (
                <SourceRow key={r} icon="folder" title={base(r)} detail={r} busy={busy && opening === r} disabled={busy} onClick={() => open(r)} />
              ))}
            </div>
          </section>
        )}

        {error && (
          <p className="notice notice--red" role="alert">
            <Icon name="warning" /> {error}
          </p>
        )}

        <p className="welcome__note">You can also drop a folder on this window.</p>
      </div>

      <footer className="welcome__footer">
        <span>
          <button type="button" className="link" onClick={onTour}>
            Take the Tour
          </button>
          {"  ·  "}
          <button type="button" className="link" onClick={() => api.openHelp("start")}>
            How it works
          </button>
          {"  ·  "}
          <button type="button" className="link" onClick={() => api.openHelp("privacy")}>
            Privacy
          </button>
          {"  ·  "}
          <button type="button" className="link" onClick={() => openUrl(DONATE_URL)}>
            Donate
          </button>
        </span>
        <Credit />
      </footer>
    </div>
  );
}
