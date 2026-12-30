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
