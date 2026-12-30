import type { ReactNode } from "react";

export type Tone = "neutral" | "green" | "orange" | "red" | "blue" | "purple";

export function Badge({ tone = "neutral", children, title }: { tone?: Tone; children: ReactNode; title?: string }) {
  return (
    <span className={`badge badge--${tone}`} title={title}>
      {children}
    </span>
  );
}

export function StatusDot({ tone, title }: { tone: Tone; title: string }) {
  return <span className={`status-dot status-dot--${tone}`} title={title} role="img" aria-label={title} />;
}
