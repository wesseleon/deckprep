// Icons in currentColor: the system's own (SF Symbols, Fluent, the Linux icon theme) where it has
// one, else a line icon drawn on a 16-unit grid.
import { useSystemIcon } from "../../systemIcons";

const PATHS = {
  drive: "M2.5 9.5h11v3a1 1 0 0 1-1 1h-9a1 1 0 0 1-1-1zM3.5 9.5l1.5-6h6l1.5 6M11 11.5h.01",
  tag: "M2.5 2.5h5l6 6-5 5-6-6zM5.25 5.25h.01",
  metronome: "M6 2h4l3 12H3zM8 10l3.5-6M5 11h6",
  folder: "M2 4.5a1 1 0 0 1 1-1h3l1.5 1.5H13a1 1 0 0 1 1 1v6a1 1 0 0 1-1 1H3a1 1 0 0 1-1-1z",
  music: "M6 12V3.5l7-1.5V10.5M6 12a2 2 0 1 1-4 0 2 2 0 0 1 4 0zM13 10.5a2 2 0 1 1-4 0 2 2 0 0 1 4 0z",
  list: "M5 4h9M5 8h9M5 12h9M2 4h.01M2 8h.01M2 12h.01",
  check: "M3 8.5l3 3 7-7",
  alert: "M8 2l6.5 11.5h-13zM8 6.5v3M8 11.5h.01",
  duplicate: "M5.5 5.5h8v8h-8zM10.5 5.5v-3h-8v8h3",
  dot: "M8 8h.01",
  info: "M8 14.5A6.5 6.5 0 1 0 8 1.5a6.5 6.5 0 0 0 0 13zM8 7.5V11M8 5h.01",
  warning: "M8 14.5A6.5 6.5 0 1 0 8 1.5a6.5 6.5 0 0 0 0 13zM8 4.5V9M8 11.5h.01",
  help: "M8 14.5A6.5 6.5 0 1 0 8 1.5a6.5 6.5 0 0 0 0 13zM6.2 6.2a1.9 1.9 0 1 1 2.6 1.8c-.5.2-.8.6-.8 1.1v.4M8 11.5h.01",
  lock: "M4 7.5h8v6.5H4zM5.5 7.5V5a2.5 2.5 0 0 1 5 0v2.5M8 10v1.5",
  shield: "M8 1.5l5.5 2v4c0 3.3-2.3 6-5.5 7-3.2-1-5.5-3.7-5.5-7v-4zM5.5 8l1.8 1.8L10.8 6",
  book: "M2 3h4.5A1.5 1.5 0 0 1 8 4.5V14a1.5 1.5 0 0 0-1.5-1.5H2zM14 3H9.5A1.5 1.5 0 0 0 8 4.5V14a1.5 1.5 0 0 1 1.5-1.5H14z",
  key: "M10 9.5a3.5 3.5 0 1 0-3.4-2.7L2 11.4V14h2.6v-1.5h1.5V11h1.4l1-1A3.5 3.5 0 0 0 10 9.5zM11 5h.01",
  keyboard: "M1.5 4h13v8h-13zM4 6.5h.01M6.5 6.5h.01M9 6.5h.01M11.5 6.5h.01M4.5 9.5h7",
  globe: "M8 14.5A6.5 6.5 0 1 0 8 1.5a6.5 6.5 0 0 0 0 13zM1.5 8h13M8 1.5c1.8 1.8 2.6 4 2.6 6.5S9.8 12.7 8 14.5C6.2 12.7 5.4 10.5 5.4 8S6.2 3.3 8 1.5z",
  trash: "M2.5 4h11M6 4V2.5h4V4M3.5 4l.8 10h7.4l.8-10M6.5 7v4.5M9.5 7v4.5",
  disc: "M8 14.5A6.5 6.5 0 1 0 8 1.5a6.5 6.5 0 0 0 0 13zM8 9.5a1.5 1.5 0 1 0 0-3 1.5 1.5 0 0 0 0 3z",
  arrowRight: "M3 8h10M9 4l4 4-4 4",
  doc: "M4 1.5h5.5l3 3v10h-8.5zM9.5 1.5v3h3M6 9.5v2M8 8v5M10 9v3",
  refresh: "M13.5 8A5.5 5.5 0 1 1 11.8 4M13.5 2v3.5H10",
  updown: "M5.5 6.5L8 4l2.5 2.5M5.5 9.5L8 12l2.5-2.5",
  chevronDown: "M4 6l4 4 4-4",
  edit: "M10.5 2.5l3 3-8 8H2.5v-3zM9 4l3 3",
  wave: "M1.5 8h1M4 5v6M6.5 3v10M9 5.5v5M11.5 4v8M14 7v2",
  search: "M7 12A5 5 0 1 0 7 2a5 5 0 0 0 0 10zM14 14l-3.5-3.5",
  sparkle: "M8 1.5l1.5 4 4 1.5-4 1.5L8 12.5 6.5 8.5l-4-1.5 4-1.5zM13 11l.7 1.8 1.8.7-1.8.7L13 16l-.7-1.8-1.8-.7 1.8-.7z",
  download: "M8 2v8.5M4.5 7L8 10.5 11.5 7M2.5 13.5h11",
  gear: "M8 10a2 2 0 1 0 0-4 2 2 0 0 0 0 4zM8 1.5v2M8 12.5v2M1.5 8h2M12.5 8h2M3.4 3.4l1.4 1.4M11.2 11.2l1.4 1.4M3.4 12.6l1.4-1.4M11.2 4.8l1.4-1.4",
  plus: "M8 3v10M3 8h10",
  close: "M4 4l8 8M12 4l-8 8",
  undo: "M4 6.5h6a3.5 3.5 0 0 1 0 7H6M6.5 3.5L3.5 6.5l3 3",
  image: "M2.5 3.5h11v9h-11zM2.5 10.5l3-3 3 3 2-2 3 3M10.5 6h.01",
  link: "M6.5 9.5l3-3M7 4.5l1-1a2.8 2.8 0 0 1 4 4l-1 1M9 11.5l-1 1a2.8 2.8 0 0 1-4-4l1-1",
  spotify: "M8 14.5A6.5 6.5 0 1 0 8 1.5a6.5 6.5 0 0 0 0 13zM4.5 6c2.5-.8 5-.6 7 .6M5 8.4c2-.6 4-.4 5.6.5M5.5 10.6c1.6-.4 3-.3 4.3.4",
  cloud: "M4.5 12.5h7a3 3 0 0 0 .4-6A4 4 0 0 0 4.3 7a2.8 2.8 0 0 0 .2 5.5z",
  chevron: "M6 4l4 4-4 4",
  convert: "M2.5 5.5h9l-2.5-2.5M13.5 10.5h-9l2.5 2.5",
  skip: "M8 14.5A6.5 6.5 0 1 0 8 1.5a6.5 6.5 0 0 0 0 13zM3.5 3.5l9 9",
  lookup: "M7 12A5 5 0 1 0 7 2a5 5 0 0 0 0 10zM14 14l-3.5-3.5M5 6h4M5 8.5h3",
  play: "M5 3.5v9l7.5-4.5z",
  heart: "M8 13.5S2.5 10.2 2.5 6.2A2.7 2.7 0 0 1 8 4.8a2.7 2.7 0 0 1 5.5 1.4c0 4-5.5 7.3-5.5 7.3z",
  heartFill: "M8 13.5S2.5 10.2 2.5 6.2A2.7 2.7 0 0 1 8 4.8a2.7 2.7 0 0 1 5.5 1.4c0 4-5.5 7.3-5.5 7.3z",
  seal: "M8 1.5l1.6 1.2 2-.2.6 1.9 1.7 1.1-.6 1.9.6 1.9-1.7 1.1-.6 1.9-2-.2L8 14.5l-1.6-1.2-2 .2-.6-1.9-1.7-1.1.6-1.9-.6-1.9 1.7-1.1.6-1.9 2 .2zM5.6 8l1.6 1.6 3.2-3.3",
  chart: "M2.5 13.5h11M4 11V7M7 11V3.5M10 11V6M13 11V8.5",
  pause: "M5 3.5v9M11 3.5v9",
  previous: "M3.5 4v8M13 4L7 8l6 4z",
  next: "M12.5 4v8M3 4l6 4-6 4z",
  grid: "M2.5 2.5h4.5v4.5H2.5zM9 2.5h4.5v4.5H9zM2.5 9h4.5v4.5H2.5zM9 9h4.5v4.5H9z",
  rows: "M5 4h9M5 8h9M5 12h9M2 4h.01M2 8h.01M2 12h.01",
  group: "M2 2.5h3v3H2zM6.5 2.5h3v3h-3zM11 2.5h3v3h-3zM2 8.5h12M2 11h12M2 13.5h12",
  volume: "M2.5 6h2.5l3.5-3v10L5 10H2.5zM11 5.5a3.5 3.5 0 0 1 0 5",
  set: "M2 13.5h12M2.5 11l3-4 3 2 5-6",
  gig: "M2.5 4h11v9.5h-11zM2.5 7h11M5.5 2.5v3M10.5 2.5v3",
  smart: "M2 4h12M4 8h8M6.5 12h3",
  mix: "M2.5 4.5h4l3 7h4M2.5 11.5h4l1-2.3M9.5 6.8l.5-2.3h3.5M12 3l1.5 1.5L12 6M12 10l1.5 1.5L12 13",
  repeat: "M3 7V6a2 2 0 0 1 2-2h8M11 2l2 2-2 2M13 9v1a2 2 0 0 1-2 2H3M5 14l-2-2 2-2",
  share: "M8 2v8.5M5 5l3-3 3 3M4.5 7.5h-1v6.5h9V7.5h-1",
} as const;

export type IconName = keyof typeof PATHS;

export function Icon({ name, small, label }: { name: IconName; small?: boolean; label?: string }) {
  const sys = useSystemIcon(name);
  const cls = small ? "icon icon--small" : "icon";
  const a11y = label ? { role: "img", "aria-label": label } : { "aria-hidden": true };
  if (sys?.mask) return <span className={`${cls} icon--system`} style={{ WebkitMaskImage: `url(${sys.mask})`, maskImage: `url(${sys.mask})` }} {...a11y} />;
  if (sys?.glyph) return <span className={`${cls} icon--glyph`} {...a11y}>{sys.glyph}</span>;
  return (
    <svg
      className={cls}
      viewBox="0 0 16 16"
      fill="none"
      stroke="currentColor"
      strokeLinecap="round"
      strokeLinejoin="round"
      role={label ? "img" : undefined}
      aria-label={label}
      aria-hidden={label ? undefined : true}
    >
      <path d={PATHS[name]} fill={name.endsWith("Fill") ? "currentColor" : undefined} />
    </svg>
  );
}
