/** A row of colour dots like System Settings → Appearance: the chosen dot gets a ring and its name below. */
export function ColorDots({ label, value, options, onChange }: { label: string; value: string; options: { value: string; label: string; color: string }[]; onChange: (v: string) => void }) {
  return (
    <div className="color-dots" role="radiogroup" aria-label={label}>
      {options.map((o) => {
        const on = o.value === value;
        return (
          <button key={o.value} type="button" role="radio" aria-checked={on} aria-label={o.label} title={o.label} className={on ? "color-dots__item color-dots__item--on" : "color-dots__item"} onClick={() => onChange(o.value)}>
            <span className="color-dots__dot" style={{ background: o.color }} />
            <span className="color-dots__name">{o.label}</span>
          </button>
        );
      })}
    </div>
  );
}
