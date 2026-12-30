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
              {/* Google's Gemini mark (via Lobe Icons): blue, with green, red and yellow fading in from three points. */}
              <linearGradient id="gemini-green" gradientUnits="userSpaceOnUse" x1="7" x2="11" y1="15.5" y2="12">
                <stop stopColor="var(--gemini-green)" />
                <stop offset="1" stopColor="var(--gemini-green)" stopOpacity="0" />
              </linearGradient>
              <linearGradient id="gemini-red" gradientUnits="userSpaceOnUse" x1="8" x2="11.5" y1="5.5" y2="11">
                <stop stopColor="var(--gemini-red)" />
                <stop offset="1" stopColor="var(--gemini-red)" stopOpacity="0" />
              </linearGradient>
              <linearGradient id="gemini-yellow" gradientUnits="userSpaceOnUse" x1="3.5" x2="17.5" y1="13.5" y2="12">
                <stop stopColor="var(--gemini-yellow)" />
                <stop offset="0.46" stopColor="var(--gemini-yellow)" stopOpacity="0" />
              </linearGradient>
            </defs>
          )}
          {gemini ? (
            ["var(--gemini-blue)", "url(#gemini-green)", "url(#gemini-red)", "url(#gemini-yellow)"].map((f) => <path key={f} d={b.path} fill={f} />)
          ) : (
            <path d={b.path} fill="currentColor" />
          )}
        </svg>
      ) : (
        <Icon name={icon} />
      )}
    </span>
  );
}
