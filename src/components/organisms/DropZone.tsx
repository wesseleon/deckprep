import { Icon } from "../atoms";

/** Shown while a folder is dragged over the window. */
export function DropZone() {
  return (
    <div className="dropzone" aria-hidden>
      <div className="dropzone__frame">
        <Icon name="folder" />
        <strong>Drop to open</strong>
        <span>A USB stick or a music folder</span>
      </div>
    </div>
  );
}
