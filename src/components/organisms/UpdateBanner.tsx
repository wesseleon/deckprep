import { Button, ProgressBar } from "../atoms";

export interface UpdateState {
  version: string;
  notes?: string;
  downloading: boolean;
  done: number;
  total: number;
  error?: string;
}

export function UpdateBanner({ u, onInstall, onDismiss }: { u: UpdateState; onInstall: () => void; onDismiss: () => void }) {
  return (
    <div className="banner" role="status">
      <span className="banner__text">
        {u.error ? `The update failed: ${u.error}` : u.downloading ? `Downloading version ${u.version}…` : `Version ${u.version} is available.`}
      </span>
      {u.downloading && !u.error ? (
        <span className="banner__progress">
          <ProgressBar value={u.done} max={u.total || 1} />
        </span>
      ) : (
        <>
          <Button variant="plain" onClick={onDismiss}>
            Later
          </Button>
          <Button variant="primary" onClick={onInstall}>
            Install and Restart
          </Button>
        </>
      )}
    </div>
  );
}
