export function Spinner({ label = "Working" }: { label?: string }) {
  return <span className="spinner" role="progressbar" aria-label={label} />;
}

export function ProgressBar({ value, max }: { value: number; max: number }) {
  const pct = max > 0 ? Math.min(100, (value / max) * 100) : 0;
  return (
    <span className="progress" role="progressbar" aria-valuenow={value} aria-valuemax={max}>
      <span className="progress__fill" style={{ width: `${pct}%` }} />
    </span>
  );
}

/** A progress ring with the percentage inside, as in the system's own progress sheets. */
export function ProgressRing({ fraction, label, tone }: { fraction: number; label: string; tone?: "green" | "orange" | "red" }) {
  const r = 26;
  const c = 2 * Math.PI * r;
  return (
    <span className={tone ? `ring ring--${tone}` : "ring"} role="progressbar" aria-valuenow={Math.round(fraction * 100)} aria-valuemin={0} aria-valuemax={100}>
      <svg viewBox="0 0 64 64" aria-hidden="true">
        <circle className="ring__track" cx="32" cy="32" r={r} />
        <circle className="ring__fill" cx="32" cy="32" r={r} strokeDasharray={c} strokeDashoffset={c * (1 - fraction)} />
      </svg>
      <span className="ring__label">{label}</span>
    </span>
  );
}
