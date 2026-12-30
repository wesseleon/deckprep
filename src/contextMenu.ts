// Right-click menus, drawn by the system (NSMenu on macOS, the native menu on Windows and Linux).
import { CheckMenuItem, Menu, MenuItem, PredefinedMenuItem } from "@tauri-apps/api/menu";
import { LogicalPosition } from "@tauri-apps/api/dpi";

export type MenuEntry = { text: string; action: () => void; enabled?: boolean; checked?: boolean } | "-";

/** The gap between a button and the menu it pulls down, as macOS draws it. */
const PULL_DOWN_GAP = 4;

/** Shows a menu at the pointer, or pulled down from `from` (a button) like a pull-down menu. */
export async function popupMenu(entries: MenuEntry[], from?: Element | null) {
  const items = await Promise.all(
    entries.map((e) =>
      e === "-"
        ? PredefinedMenuItem.new({ item: "Separator" })
        : e.checked !== undefined
          ? CheckMenuItem.new({ text: e.text, action: e.action, enabled: e.enabled ?? true, checked: e.checked })
          : MenuItem.new({ text: e.text, action: e.action, enabled: e.enabled ?? true }),
    ),
  );
  const r = from?.getBoundingClientRect();
  await (await Menu.new({ items })).popup(r ? new LogicalPosition(r.left, r.bottom + PULL_DOWN_GAP) : undefined);
}

/** What each system calls showing a file in its file manager. */
export const revealLabel = (platform: string) => (platform === "macos" ? "Show in Finder" : platform === "windows" ? "Show in File Explorer" : "Show in Folder");
