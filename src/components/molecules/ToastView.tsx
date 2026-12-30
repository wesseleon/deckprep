import type { Toast } from "../../feedback";
import { AppIcon, Icon } from "../atoms";

const ICON = { success: "check", info: "info", error: "warning" } as const;

/** One notification: an icon, a line or two, and maybe an action. */
export function ToastView({ t, onDismiss }: { t: Toast; onDismiss: () => void }) {
  return (
    <div className={`toast toast--${t.kind}${t.leaving ? " toast--leaving" : ""}`} role={t.kind === "error" ? "alert" : "status"}>
      {/* macOS: the app icon with a small status badge, as a notification banner shows it. */}
      <span className="toast__app" aria-hidden>
        <AppIcon size={38} />
        {t.kind !== "info" && (
          <span className="toast__badge">
            <Icon name={ICON[t.kind]} small />
          </span>
        )}
      </span>
      <span className="toast__icon">
        <Icon name={ICON[t.kind]} />
      </span>
      <div className="toast__text">
        <strong>{t.title}</strong>
        {t.detail && <span>{t.detail}</span>}
      </div>
      {t.action && (
        <button
          type="button"
          className="toast__action"
          onClick={() => {
            t.action?.run();
            onDismiss();
          }}
        >
          {t.action.label}
        </button>
      )}
      <button type="button" className="toast__close" aria-label="Dismiss" onClick={onDismiss}>
        <Icon name="close" small />
      </button>
    </div>
  );
}
