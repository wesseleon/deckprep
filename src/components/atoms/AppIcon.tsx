import light from "../../assets/app-icon.png";
import dark from "../../assets/app-icon-dark.png";

/** The app icon, in its light or dark rendering to match the theme. */
export function AppIcon({ size, className }: { size: number; className?: string }) {
  return (
    <span className={className}>
      <img className="only-light" src={light} alt="" width={size} height={size} draggable={false} />
      <img className="only-dark" src={dark} alt="" width={size} height={size} draggable={false} />
    </span>
  );
}
