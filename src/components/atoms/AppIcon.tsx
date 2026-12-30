import icon from "../../assets/app-icon.png";

/** The app icon in its default yellow-green rendering, in light and dark mode alike. */
export function AppIcon({ size, className }: { size: number; className?: string }) {
  return (
    <span className={className}>
      <img src={icon} alt="" width={size} height={size} draggable={false} />
    </span>
  );
}
