import type { ReactNode } from "react";

/** A label beside (or above) a control, with the old value under it when changed. */
export function Field({ label, children, was, stacked, hint }: { label: string; children: ReactNode; was?: string | null; stacked?: boolean; hint?: ReactNode }) {
  return (
    <label className={stacked ? "field field--stacked" : "field"}>
      <span className="field__label">{label}</span>
      <span className="field__control">
        {children}
        {was !== undefined && was !== null && <span className="field__was">Was: {was === "" ? "empty" : was}</span>}
        {hint && <span className="field__hint">{hint}</span>}
      </span>
    </label>
  );
}

export function FieldGroup({ title, children, actions }: { title?: string; children: ReactNode; actions?: ReactNode }) {
  return (
    <section className="field-group">
      {(title || actions) && (
        <header className="field-group__header">
          {title && <h3 className="field-group__title">{title}</h3>}
          {actions}
        </header>
      )}
      {children}
    </section>
  );
}

/** A grouped list of rows, as in a macOS inspector or Settings form. */
export function FormRows({ children }: { children: ReactNode }) {
  return <div className="form-rows">{children}</div>;
}

/** One row: the label on the left, the value on the right. A changed value gets a dot; its tooltip says what it was. */
export function FormRow({ label, was, children, readOnly }: { label: string; was?: string; children: ReactNode; readOnly?: boolean }) {
  const changed = was !== undefined;
  const Tag = readOnly ? "div" : "label";
  return (
    <Tag className={["form-row", changed && "form-row--changed", readOnly && "form-row--static"].filter(Boolean).join(" ")} title={changed ? `Was: ${was || "empty"}` : undefined}>
      <span className="form-row__label">
        {changed && <span className="form-row__dot" aria-label="Changed" />}
        {label}
      </span>
      <span className="form-row__value">{children}</span>
    </Tag>
  );
}

/** A note under a group of rows, as macOS Settings puts under a section. */
export function FormNote({ children }: { children: ReactNode }) {
  return <p className="form-note">{children}</p>;
}
