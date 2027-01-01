import { LIBRARY_VIEWS, type LibraryViewKind } from "./filters";
// The macOS menu bar. Windows and Linux apps of this kind keep their
// commands in the window, so they get no menu bar.
import { Menu, MenuItem, PredefinedMenuItem, Submenu } from "@tauri-apps/api/menu";
import { getVersion } from "@tauri-apps/api/app";
import appIcon from "./assets/app-icon.png";
import { openUrl } from "@tauri-apps/plugin-opener";
import { invoke } from "@tauri-apps/api/core";
import { AUTHOR, AUTHOR_URL, DONATE_URL } from "./config";

/** AppKit's About panel, with the LEEEON mark in the credit line. */
async function showAbout() {
  await invoke("show_about", {
    view: { name: "Deckprep", version: await getVersion(), author: AUTHOR, url: AUTHOR_URL, legal: "© 2026 · MIT licence", icon: await iconData() },
  });
}

/** The app icon as base64, for a dev run, which has no app bundle to take it from. A built
 *  app's page may not fetch its own files (connect-src in tauri.conf.json), and doesn't need
 *  to: the panel then shows the bundle's icon. */
async function iconData(): Promise<string | undefined> {
  try {
    const bytes = new Uint8Array(await (await fetch(appIcon)).arrayBuffer());
    let bin = "";
    for (let i = 0; i < bytes.length; i += 0x8000) bin += String.fromCharCode(...bytes.subarray(i, i + 0x8000));
    return btoa(bin);
  } catch {
    return undefined;
  }
}

export interface MenuActions {
  settings: () => void;
  openFolder: () => void;
  importPlaylist: () => void;
  apply: () => void;
  analyze: () => void;
  lookup: () => void;
  checkUpdates: () => void;
  help: (topic?: string) => void;
  tour: () => void;
  view: (v: "icons" | "list") => void;
  find: () => void;
  inspector: () => void;
  back: () => void;
  forward: () => void;
  /** Goes to a library view (All Tracks, Duplicates, …), listed in the sidebar or not. */
  show: (kind: LibraryViewKind) => void;
}

export async function installMacMenu(a: MenuActions) {
  const sep = () => PredefinedMenuItem.new({ item: "Separator" });
  const item = (text: string, action: () => void, accelerator?: string) => MenuItem.new({ text, action, accelerator });
  const app = await Submenu.new({
    text: "Deckprep",
    items: [
      await item("About Deckprep", () => void showAbout()),
      await item("Check for Updates…", a.checkUpdates),
      await sep(),
      await item("Settings…", a.settings, "CmdOrCtrl+,"),
      await sep(),
      await PredefinedMenuItem.new({ item: "Services" }),
      await sep(),
      await PredefinedMenuItem.new({ item: "Hide" }),
      await PredefinedMenuItem.new({ item: "HideOthers" }),
      await PredefinedMenuItem.new({ item: "ShowAll" }),
      await sep(),
      await PredefinedMenuItem.new({ item: "Quit" }),
    ],
  });
  const file = await Submenu.new({
    text: "File",
    items: [
      await item("Open Folder…", a.openFolder, "CmdOrCtrl+O"),
      await item("Import…", a.importPlaylist, "CmdOrCtrl+I"),
      await sep(),
      await item("Apply Changes…", a.apply, "CmdOrCtrl+S"),
      await sep(),
      await PredefinedMenuItem.new({ item: "CloseWindow" }),
    ],
  });
  // Text fields need these for copy, paste and undo to work.
  const edit = await Submenu.new({
    text: "Edit",
    items: [
      await PredefinedMenuItem.new({ item: "Undo" }),
      await PredefinedMenuItem.new({ item: "Redo" }),
      await sep(),
      await PredefinedMenuItem.new({ item: "Cut" }),
      await PredefinedMenuItem.new({ item: "Copy" }),
      await PredefinedMenuItem.new({ item: "Paste" }),
      await PredefinedMenuItem.new({ item: "SelectAll" }),
      await sep(),
      await item("Find", a.find, "CmdOrCtrl+F"),
    ],
  });
  const tracks = await Submenu.new({
    text: "Tracks",
    items: [await item("Analyze", a.analyze, "CmdOrCtrl+Shift+A"), await item("Find Info", a.lookup, "CmdOrCtrl+Shift+F")],
  });
  // As in Finder's View and Go menus.
  const view = await Submenu.new({
    text: "View",
    items: [
      await item("as Icons", () => a.view("icons"), "CmdOrCtrl+1"),
      await item("as List", () => a.view("list"), "CmdOrCtrl+2"),
      await sep(),
      await item("Show or Hide Inspector", a.inspector, "Alt+CmdOrCtrl+I"),
      await sep(),
      ...(await Promise.all(LIBRARY_VIEWS.map((v) => item(v.label, () => a.show(v.kind))))),
      await sep(),
      await item("Back", a.back, "CmdOrCtrl+["),
      await item("Forward", a.forward, "CmdOrCtrl+]"),
      await sep(),
      await PredefinedMenuItem.new({ item: "Fullscreen" }),
    ],
  });
  const win = await Submenu.new({
    text: "Window",
    items: [await PredefinedMenuItem.new({ item: "Minimize" }), await PredefinedMenuItem.new({ item: "Maximize" })],
  });
  const help = await Submenu.new({
    text: "Help",
    items: [
      await item("Deckprep Help", () => a.help("start"), "CmdOrCtrl+?"),
      await item("Welcome Tour", () => a.tour()),
      await item("Supported Players", () => a.help("players")),
      await item("Keyboard Shortcuts", () => a.help("shortcuts")),
      await sep(),
      await item("Privacy & Security", () => a.help("privacy")),
      await item("Troubleshooting", () => a.help("trouble")),
      await sep(),
      await item("Donate to Deckprep…", () => openUrl(DONATE_URL)),
    ],
  });
  const menu = await Menu.new({ items: [app, file, edit, tracks, view, win, help] });
  await menu.setAsAppMenu();
  await win.setAsWindowsMenuForNSApp();
  await help.setAsHelpMenuForNSApp();
}
