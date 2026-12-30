import { dismiss, useToasts } from "../../feedback";
import { ToastView } from "../molecules";

export function Toasts() {
  const ts = useToasts();
  return (
    <div className="toasts" aria-live="polite">
      {ts.map((t) => (
        <ToastView key={t.id} t={t} onDismiss={() => dismiss(t.id)} />
      ))}
    </div>
  );
}
