import { Icon, Spinner, type IconName } from "../atoms";

/** A row in the welcome window's list: a drive, a folder, a recent place. */
export function SourceRow({ icon, title, detail, hint, onClick, busy, disabled }: { icon: IconName; title: string; detail?: string; hint?: string; onClick: () => void; busy?: boolean; disabled?: boolean }) {
  return (
    <button type="button" className="source" onClick={onClick} disabled={disabled} aria-busy={busy || undefined}>
      <span className="source__icon">{busy ? <Spinner /> : <Icon name={icon} />}</span>
      <span className="source__title">{title}</span>
      {detail && <span className="source__detail">{detail}</span>}
      {hint ? <kbd className="source__hint">{hint}</kbd> : <Icon name="chevron" small />}
    </button>
  );
}
