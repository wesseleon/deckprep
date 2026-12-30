import type { ReactNode } from "react";

interface Props {
  checked: boolean;
  onChange: (checked: boolean) => void;
  children?: ReactNode;
  hint?: ReactNode;
  disabled?: boolean;
  /** A switch instead of a checkbox (Windows and GNOME settings use switches). */
  asSwitch?: boolean;
}

export function Toggle({ checked, onChange, children, hint, disabled, asSwitch }: Props) {
  return (
    <label className={["toggle", disabled && "toggle--disabled"].filter(Boolean).join(" ")}>
      <input
        type="checkbox"
        className={asSwitch ? "toggle__switch" : "toggle__box"}
        role={asSwitch ? "switch" : undefined}
        checked={checked}
        disabled={disabled}
        onChange={(e) => onChange(e.target.checked)}
      />
      <span className="toggle__text">
        {children}
        {hint && <span className="toggle__hint">{hint}</span>}
      </span>
    </label>
  );
}
