import { Icon } from "./Icon";
import type { Option } from "./Select";

/**
 * A pop-up menu for settings rows: borderless with up/down chevrons on
 * macOS, a combo box on Windows, a drop-down on GNOME.
 */
export function Popup<T extends string>({ value, options, onChange, label, disabled, className }: { value: T; options: Option<T>[]; onChange: (v: T) => void; label: string; disabled?: boolean; className?: string }) {
  const mac = document.documentElement.dataset.platform === "macos";
  return (
    <span className={className ? `popup ${className}` : "popup"}>
      <select aria-label={label} value={value} disabled={disabled} onChange={(e) => onChange(e.target.value as T)}>
        {options.map((o) => (
          <option key={o.value} value={o.value} disabled={o.disabled}>
            {o.label}
          </option>
        ))}
      </select>
      <span className="popup__chevron" aria-hidden="true">
        <Icon name={mac ? "updown" : "chevronDown"} small />
      </span>
    </span>
  );
}
