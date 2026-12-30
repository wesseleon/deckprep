import { forwardRef, type InputHTMLAttributes } from "react";

interface Props extends InputHTMLAttributes<HTMLInputElement> {
  changed?: boolean;
  mono?: boolean;
}

export const TextField = forwardRef<HTMLInputElement, Props>(function TextField({ changed, mono, className, ...rest }, ref) {
  const cls = ["text-field", changed && "text-field--changed", mono && "text-field--mono", className].filter(Boolean).join(" ");
  return <input ref={ref} className={cls} spellCheck={false} autoComplete="off" autoCorrect="off" {...rest} />;
});
