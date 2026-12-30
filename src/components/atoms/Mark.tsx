// The LEEEON mark (45×28), in currentColor.
import { openUrl } from "@tauri-apps/plugin-opener";
import { AUTHOR_URL } from "../../config";
const D = "M 41.867 12.132 L 43.043 13.309 C 43.123 13.388 43.123 13.517 43.043 13.597 L 31.177 25.463 C 29.387 27.253 26.485 27.253 24.694 25.463 L 23.729 24.497 C 23.649 24.417 23.649 24.288 23.729 24.209 L 24.905 23.032 L 26.082 21.856 C 26.161 21.776 26.29 21.776 26.37 21.856 L 27.335 22.822 C 27.667 23.153 28.204 23.153 28.536 22.822 L 40.402 10.956 C 40.481 10.876 40.61 10.876 40.69 10.956 Z M 23.831 3.078 C 26.08 0.83 29.602 0.482 32.247 2.245 C 35.749 4.58 36.24 9.534 33.264 12.51 L 20.348 25.426 C 18.538 27.236 15.602 27.236 13.792 25.426 L 1.958 13.592 C 1.879 13.513 1.879 13.384 1.958 13.304 L 4.311 10.951 C 4.391 10.871 4.52 10.871 4.599 10.951 L 16.433 22.785 C 16.785 23.137 17.355 23.137 17.707 22.785 L 30.622 9.869 C 31.932 8.56 31.716 6.38 30.175 5.353 C 29.011 4.577 27.462 4.73 26.473 5.719 L 23.823 8.369 C 23.094 9.098 21.912 9.098 21.182 8.369 L 18.533 5.719 C 17.544 4.73 15.994 4.577 14.83 5.353 C 13.29 6.38 13.074 8.56 14.383 9.869 L 21.268 16.754 C 21.347 16.833 21.347 16.962 21.268 17.042 L 20.091 18.218 L 18.915 19.395 C 18.835 19.474 18.706 19.474 18.626 19.395 L 11.742 12.51 C 8.766 9.534 9.257 4.58 12.759 2.245 C 15.404 0.482 18.926 0.83 21.174 3.078 L 22.359 4.263 C 22.438 4.343 22.567 4.343 22.647 4.263 Z";

export function Mark({ height = 12 }: { height?: number }) {
  return (
    <svg className="mark" viewBox="0 0 45 28" height={height} width={(height * 45) / 28} aria-hidden="true" focusable="false">
      <path d={D} fill="currentColor" />
    </svg>
  );
}

/** "Made with love by ⟨mark⟩ LEEEON", the credit line. */
export function Credit({ place }: { place?: boolean }) {
  return (
    <span className="credit">
      Made with love by
      <a
        className="credit__link"
        href={AUTHOR_URL}
        onClick={(e) => {
          e.preventDefault();
          openUrl(AUTHOR_URL).catch(() => window.open(AUTHOR_URL, "_blank"));
        }}
      >
        <Mark /> LEEEON
      </a>
      {place && <span className="credit__place"> · Amsterdam, NL · 2026</span>}
    </span>
  );
}
