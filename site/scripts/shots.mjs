// Copies the README screenshots and the app icon into public/, so the page
// shows the same pictures as the README. WebP when cwebp is installed.
import { execFileSync } from "node:child_process";
import { copyFileSync, mkdirSync, readdirSync } from "node:fs";
import { join } from "node:path";

const root = new URL("../..", import.meta.url).pathname;
const out = new URL("../public/shots", import.meta.url).pathname;
mkdirSync(out, { recursive: true });

let webp = true;
try { execFileSync("cwebp", ["-version"], { stdio: "ignore" }); } catch { webp = false; }

for (const f of readdirSync(join(root, "docs/screenshots")).filter((f) => f.endsWith(".png"))) {
  const src = join(root, "docs/screenshots", f);
  if (webp) execFileSync("cwebp", ["-quiet", "-q", "86", src, "-o", join(out, f.replace(/\.png$/, ".webp"))]);
  else copyFileSync(src, join(out, f));
}
copyFileSync(join(root, "src-tauri/icons/128x128@2x.png"), new URL("../public/icon.png", import.meta.url).pathname);
copyFileSync(join(root, "src-tauri/icons/32x32.png"), new URL("../public/favicon.png", import.meta.url).pathname);
console.log(`screenshots copied${webp ? " as WebP" : ""}`);
