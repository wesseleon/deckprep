import { imageUrl, type Artwork } from "../../api";
import { Icon } from "../atoms";

export function CoverArt({ art, size = "large", label }: { art: Artwork | null; size?: "thumb" | "small" | "large"; label?: string }) {
  const src = imageUrl(size === "large" ? art?.path : art?.thumb);
  return (
    <span className={`cover cover--${size}`} title={label}>
      {src ? <img src={src} alt={label ?? ""} draggable={false} loading="lazy" /> : <Icon name="music" small={size === "thumb"} />}
    </span>
  );
}
