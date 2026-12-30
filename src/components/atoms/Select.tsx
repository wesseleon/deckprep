import type { SelectHTMLAttributes } from "react";

export interface Option<T extends string> {
  value: T;
  label: string;
  disabled?: boolean;
}

interface Props<T extends string> extends Omit<SelectHTMLAttributes<HTMLSelectElement>, "onChange" | "value"> {
  value: T;
  options: Option<T>[];
  onChange: (value: T) => void;
  changed?: boolean;
}

export function Select<T extends string>({ value, options, onChange, changed, className, ...rest }: Props<T>) {
  const cls = ["select", changed && "select--changed", className].filter(Boolean).join(" ");
  return (
    <select className={cls} value={value} onChange={(e) => onChange(e.target.value as T)} {...rest}>
      {options.map((o) => (
        <option key={o.value} value={o.value} disabled={o.disabled}>
          {o.label}
        </option>
      ))}
    </select>
  );
}
