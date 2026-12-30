import type { ButtonHTMLAttributes, ReactNode } from "react";
import { Icon, type IconName } from "./Icon";

type Variant = "default" | "primary" | "plain" | "link" | "danger";

interface Props extends ButtonHTMLAttributes<HTMLButtonElement> {
  variant?: Variant;
  icon?: IconName;
  large?: boolean;
  children?: ReactNode;
}

export function Button({ variant = "default", icon, large, children, className, type = "button", ...rest }: Props) {
  const cls = ["button", `button--${variant}`, large && "button--large", !children && "button--icon-only", className].filter(Boolean).join(" ");
  return (
    <button type={type} className={cls} {...rest}>
      {icon && <Icon name={icon} />}
      {children && <span>{children}</span>}
    </button>
  );
}
