import { BRANDS } from "../../brands";
import { Icon, type IconName } from "./Icon";

/**
 * A service's mark on a rounded tile, as in Settings: the logo in white on the brand colour.
 * Without a logo it shows a system symbol (local AIs, other servers) on a neutral tile.
 */
export function BrandMark({ brand, icon = "sparkle", large }: { brand?: string; icon?: IconName; large?: boolean }) {
  const b = brand ? BRANDS[brand] : undefined;
  const gemini = brand === "gemini";
  const cls = ["brand-mark", gemini && "brand-mark--gemini", large && "brand-mark--large", brand === "apple-ai" && "brand-mark--apple-ai", !b && brand !== "apple-ai" && "brand-mark--plain"].filter(Boolean).join(" ");
  return (
    <span className={cls} style={b && !gemini ? { background: b.hex } : undefined} aria-hidden>
      {b ? (
        <svg viewBox="0 0 24 24" className="brand-mark__logo">
          {gemini && (
            <defs>
              {/* Gemini's star: blue to purple to rose, on white, as in Settings. */}
              <linearGradient id="gemini-star" x1="0" y1="1" x2="1" y2="0">
                <stop offset="0" stopColor="var(--gemini-1)" />
                <stop offset="0.55" stopColor="var(--gemini-2)" />
                <stop offset="1" stopColor="var(--gemini-3)" />
              </linearGradient>
            </defs>
          )}
          <path d={b.path} fill={gemini ? "url(#gemini-star)" : "currentColor"} />
        </svg>
      ) : (
        <Icon name={icon} />
      )}
    </span>
  );
}
