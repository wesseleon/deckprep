// Right-click menus, drawn by the system (NSMenu on macOS, the native menu on Windows and Linux).
import { CheckMenuItem, Menu, MenuItem, PredefinedMenuItem } from "@tauri-apps/api/menu";

export type MenuEntry = { text: string; action: () => void; enabled?: boolean; checked?: boolean } | "-";

export async function popupMenu(entries: MenuEntry[]) {
  const items = await Promise.all(
    entries.map((e) =>
      e === "-"
        ? PredefinedMenuItem.new({ item: "Separator" })
        : e.checked !== undefined
          ? CheckMenuItem.new({ text: e.text, action: e.action, enabled: e.enabled ?? true, checked: e.checked })
          : MenuItem.new({ text: e.text, action: e.action, enabled: e.enabled ?? true }),
    ),
  );
  await (await Menu.new({ items })).popup();
}

/** What each system calls showing a file in its file manager. */
export const revealLabel = (platform: string) => (platform === "macos" ? "Show in Finder" : platform === "windows" ? "Show in File Explorer" : "Show in Folder");
