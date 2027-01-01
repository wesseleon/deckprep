import React from "react";
import ReactDOM from "react-dom/client";
import { platform } from "@tauri-apps/plugin-os";
import App from "./App";
import { api, onSettingsChanged, type SettingsView } from "./api";
import { loadSystemIcons } from "./systemIcons";
import { HelpWindow, SettingsWindow, type Pane } from "./components/organisms";
import "./styles/tokens.css";
import "./styles/base.css";
import "./components/atoms/atoms.css";
import "./components/molecules/molecules.css";
import "./components/organisms/organisms.css";
import "./components/organisms/prefs.css";

async function start() {
  // In a plain browser during development, stand in for the Rust side.
  if (import.meta.env.DEV && !("__TAURI_INTERNALS__" in window)) (await import("./dev/mock")).installMock();

  // The platform picks native metrics, fonts and colours from tokens.css.
  let os = (window as unknown as { __MOCK_PLATFORM__?: string }).__MOCK_PLATFORM__ ?? "";
  if (!os) {
    try {
      os = platform();
    } catch {
      os = navigator.userAgent.includes("Mac") ? "macos" : navigator.userAgent.includes("Windows") ? "windows" : "linux";
    }
  }
  document.documentElement.dataset.platform = os === "macos" || os === "windows" ? os : "linux";
  render();
}

// No browser context menu or reload shortcuts: this is an app, not a page.
window.addEventListener("contextmenu", (e) => {
  if (!(e.target as HTMLElement).closest("input, textarea")) e.preventDefault();
});

function render() {
  const platform = document.documentElement.dataset.platform ?? "linux";
  loadSystemIcons(platform);
  // The Settings window loads the same page at #settings/<pane>.
  // The Settings and Help windows load the same page at #settings/<pane> and #help/<topic>.
  const m = location.hash.match(/^#(settings|help)(?:\/(\w+))?/);
  document.documentElement.dataset.window = m?.[1] ?? "main";
  const view = !m ? <App platform={platform} /> : m[1] === "help" ? <HelpWindow platform={platform} initialTopic={m[2] ?? "start"} /> : <SettingsWindow platform={platform} initialPane={(m[2] as Pane) ?? "general"} />;
  ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(<React.StrictMode>{view}</React.StrictMode>);
  // Every window follows the theme and the Liquid Glass setting.
  const look = (v: SettingsView) => {
    const root = document.documentElement;
    root.dataset.glass = v.settings.glass && v.glassSupported ? "on" : "off";
    root.dataset.mica = v.mica ? "on" : "off";
    if (v.settings.theme === "system") delete root.dataset.theme;
    else root.dataset.theme = v.settings.theme;
  };
  api.getSettings().then(look, () => {});
  onSettingsChanged(look);
}

start();
