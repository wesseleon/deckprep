import { useEffect, useRef, type ReactNode } from "react";

/** A modal sheet: centred on Windows and Linux, hanging from the toolbar on macOS. */
/** `centered`: the title over a centred control, such as a segmented control choosing the sheet's mode. */
export function Dialog({ title, children, footer, onClose, wide, centered }: { title: string; children: ReactNode; footer?: ReactNode; onClose?: () => void; wide?: boolean; centered?: boolean }) {
  const ref = useRef<HTMLDialogElement>(null);
  useEffect(() => {
    const d = ref.current;
    if (d && !d.open) d.showModal();
    // showModal focuses the first control, which shows a focus ring as if Tab had been
    // pressed. Focus goes to the field marked data-autofocus instead, else the sheet itself.
    (d?.querySelector<HTMLElement>("[data-autofocus]") ?? d)?.focus();
    return () => d?.close();
  }, []);
  return (
    <dialog
      ref={ref}
      className={wide ? "dialog dialog--wide" : "dialog"}
      tabIndex={-1}
      onCancel={(e) => {
        e.preventDefault();
        onClose?.();
      }}
    >
      <header className={centered ? "dialog__header dialog__header--centered" : "dialog__header"}>
        <h2 className="dialog__title">{title}</h2>
      </header>
      <div className="dialog__body">{children}</div>
      {footer && <footer className="dialog__footer">{footer}</footer>}
    </dialog>
  );
}
