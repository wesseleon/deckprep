import type { ReactNode } from "react";

/** A titled group of settings rows: a grouped form box on macOS and GNOME, cards on Windows. */
export function PrefGroup({ title, footer, children }: { title?: string; footer?: ReactNode; children: ReactNode }) {
  return (
    <section className="pref-group">
      {title && <h2 className="pref-group__title">{title}</h2>}
      <div className="pref-group__box">{children}</div>
      {footer && <p className="pref-group__footer">{footer}</p>}
    </section>
  );
}

/** One setting: its name and a short description, with the control at the trailing edge. */
export function PrefRow({ title, description, children, stacked }: { title: string; description?: ReactNode; children?: ReactNode; stacked?: boolean }) {
  return (
    <div className={stacked ? "pref-row pref-row--stacked" : "pref-row"}>
      <div className="pref-row__text">
        <span className="pref-row__title">{title}</span>
        {description && <span className="pref-row__description">{description}</span>}
      </div>
      {children && <div className="pref-row__control">{children}</div>}
    </div>
  );
}
