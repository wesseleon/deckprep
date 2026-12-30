// Small, non-blocking feedback: "Analyzed 24 tracks", "Saved", errors.
// Anything can call toast(); the Toasts organism shows them.
import { message } from "@tauri-apps/plugin-dialog";
import { useSyncExternalStore } from "react";

export type ToastKind = "success" | "info" | "error";
export interface Toast {
  id: number;
  kind: ToastKind;
  title: string;
  detail?: string;
  action?: { label: string; run: () => void };
  leaving?: boolean;
}

let toasts: Toast[] = [];
let next = 1;
const subs = new Set<() => void>();
const emit = () => subs.forEach((f) => f());

export function dismiss(id: number) {
  toasts = toasts.map((t) => (t.id === id ? { ...t, leaving: true } : t));
  emit();
  // Let the exit animation play before removing it.
  window.setTimeout(() => {
    toasts = toasts.filter((t) => t.id !== id);
    emit();
  }, 220);
}

// macOS has no in-window banners. There, news goes to the window's subtitle in the toolbar
// for a few seconds (as Finder and Xcode show status), and errors to an alert.
let status: string | null = null;
let statusTimer = 0;
const statusSubs = new Set<() => void>();
const isMac = () => document.documentElement.dataset.platform === "macos";

export function useStatus() {
  return useSyncExternalStore(
    (f) => {
      statusSubs.add(f);
      return () => statusSubs.delete(f);
    },
    () => status,
  );
}

export function toast(kind: ToastKind, title: string, opts: { detail?: string; action?: Toast["action"]; sticky?: boolean } = {}) {
  if (isMac()) {
    if (kind === "error") {
      message(opts.detail ?? "", { title, kind: "error" }).catch(console.error);
    } else {
      status = opts.detail ? `${title} · ${opts.detail}` : title;
      statusSubs.forEach((f) => f());
      window.clearTimeout(statusTimer);
      statusTimer = window.setTimeout(() => {
        status = null;
        statusSubs.forEach((f) => f());
      }, 4000);
    }
    return 0;
  }
  const id = next++;
  toasts = [...toasts.slice(-3), { id, kind, title, detail: opts.detail, action: opts.action }];
  emit();
  if (!opts.sticky) window.setTimeout(() => dismiss(id), kind === "error" ? 8000 : 3600);
  return id;
}

export function useToasts() {
  return useSyncExternalStore(
    (f) => {
      subs.add(f);
      return () => subs.delete(f);
    },
    () => toasts,
  );
}

/** Plural helper for feedback text. */
export const n = (count: number, one: string, many = `${one}s`) => `${count} ${count === 1 ? one : many}`;
