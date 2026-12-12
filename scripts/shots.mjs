#!/usr/bin/env node
// Layout check + screenshots for TekNote, run against the built frontend in browser demo mode.
// For each layout (desktop, narrow, large font) and each screen it fails on:
//   - any console error or page error
//   - horizontal page scroll
//   - text cut off by a hidden overflow with no "..." ellipsis
//   - a button/field that sticks out of the window or of a non-scrolling parent
//   - two buttons/fields that overlap
// Saves docs/shots/*.png. Usage: npm run build && node scripts/shots.mjs
import { chromium } from "playwright";
import { createServer } from "node:http";
import { readFile } from "node:fs/promises";
import { mkdirSync } from "node:fs";
import { dirname, extname, join, normalize } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const PORT = 4179;
const BASE = "http://127.0.0.1:" + PORT + "/";
const CHROME = process.env.CHROME_PATH || "/usr/bin/google-chrome";
const OUT = join(root, "docs", "shots");
mkdirSync(OUT, { recursive: true });

const STAT = "01JF3Y8ZQ9K0M7R6N2V4T8XCDE";
const STICKY = "01JF3Y8ZQ9K0M7R6N2V4T8XCDM";
const SCREENS = [
  { name: "main", url: "?page=" + STAT, ready: ".prose h1, .prose p" },
  { name: "settings", url: "?dialog=settings", ready: ".modal .settings-grid" },
  { name: "about", url: "?dialog=about", ready: ".modal .about" },
  { name: "import", url: "?dialog=import", ready: ".modal .tabs" },
  { name: "sticky", url: "#/sticky/" + STICKY, ready: ".sticky .s-text" },
  { name: "jungle", url: "?page=" + STAT, ready: ".prose h1, .prose p", theme: "jungle" },
];
const LAYOUTS = [
  { name: "desktop", viewport: { width: 1440, height: 900 }, scale: 1.5, fontSize: 15, shots: true },
  { name: "narrow", viewport: { width: 700, height: 900 }, scale: 1, fontSize: 15 },
  { name: "large-font", viewport: { width: 1440, height: 900 }, scale: 2, fontSize: 30 },
];

// Tiny static server for dist/ (no extra processes to leave behind).
const TYPES = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css", ".png": "image/png", ".svg": "image/svg+xml", ".json": "application/json", ".ico": "image/x-icon" };
function startServer() {
  const dist = join(root, "dist");
  const server = createServer(async (req, res) => {
    const path = decodeURIComponent(new URL(req.url, BASE).pathname);
    const file = normalize(join(dist, path === "/" ? "index.html" : path));
    if (!file.startsWith(dist)) { res.writeHead(403).end(); return; }
    try {
      const body = await readFile(file);
      res.writeHead(200, { "content-type": TYPES[extname(file)] || "application/octet-stream" }).end(body);
    } catch { res.writeHead(404).end("not found"); }
  });
  return new Promise((resolve) => server.listen(PORT, "127.0.0.1", () => resolve(server)));
}

// Runs inside the page. Returns a list of human-readable layout problems.
function audit() {
  const problems = [];
  const visible = (el) => {
    const r = el.getBoundingClientRect();
    const cs = getComputedStyle(el);
    return r.width > 0 && r.height > 0 && cs.visibility !== "hidden" && cs.display !== "none" && Number(cs.opacity) > 0.01;
  };
  const label = (el) => {
    const id = el.tagName.toLowerCase() + (el.className && typeof el.className === "string" ? "." + el.className.trim().split(/\s+/).join(".") : "");
    const text = (el.getAttribute("aria-label") || el.getAttribute("title") || el.textContent || el.value || "").trim().slice(0, 40);
    return id + (text ? ' "' + text + '"' : "");
  };
  if (document.documentElement.scrollWidth > window.innerWidth + 1) problems.push("page scrolls sideways: " + document.documentElement.scrollWidth + " > " + window.innerWidth);
  const all = [...document.querySelectorAll("body *")].filter(visible);
  for (const el of all) {
    const cs = getComputedStyle(el);
    const clips = ["hidden", "clip"].includes(cs.overflowX);
    if (clips && el.scrollWidth > el.clientWidth + 1 && el.textContent.trim()) {
      const ok = cs.textOverflow === "ellipsis" || cs.webkitLineClamp !== "none" || el.matches(".prose, .prose *, .ed-body, .sidebar, .list-scroll, .modal, .app, .sticky, .editor, .pagelist, .sticky-demo-frame");
      if (!ok) problems.push("text cut off: " + label(el) + " (" + el.scrollWidth + " > " + el.clientWidth + ")");
    }
  }
  const controls = all.filter((el) => el.matches("button, input, select, textarea, a[href]") && !el.closest("[aria-hidden='true']"));
  const clipBox = (el) => {
    for (let p = el.parentElement; p; p = p.parentElement) {
      const cs = getComputedStyle(p);
      if (/(auto|scroll)/.test(cs.overflowX + cs.overflowY)) return null; // scrolling parent: off-screen is fine
      if (/(hidden|clip)/.test(cs.overflowX + cs.overflowY)) return p.getBoundingClientRect();
    }
    return { left: 0, top: 0, right: window.innerWidth, bottom: window.innerHeight };
  };
  for (const el of controls) {
    const r = el.getBoundingClientRect();
    const box = clipBox(el);
    if (box && (r.left < box.left - 1 || r.right > box.right + 1 || r.top < box.top - 1 || r.bottom > box.bottom + 1)) problems.push("control sticks out: " + label(el));
  }
  for (let i = 0; i < controls.length; i++) {
    for (let j = i + 1; j < controls.length; j++) {
      const a = controls[i], b = controls[j];
      if (a.contains(b) || b.contains(a)) continue;
      const ra = a.getBoundingClientRect(), rb = b.getBoundingClientRect();
      const w = Math.min(ra.right, rb.right) - Math.max(ra.left, rb.left);
      const h = Math.min(ra.bottom, rb.bottom) - Math.max(ra.top, rb.top);
      if (w > 2 && h > 2) {
        // Only count it when both are actually on top at the overlap (e.g. not hidden behind a modal).
        const x = Math.max(ra.left, rb.left) + w / 2, y = Math.max(ra.top, rb.top) + h / 2;
        const top = document.elementFromPoint(x, y);
        if (top && (a.contains(top) || b.contains(top))) {
          const modal = document.querySelector(".modal-backdrop");
          if (modal && (!modal.contains(a) || !modal.contains(b))) continue;
          problems.push("controls overlap: " + label(a) + " / " + label(b));
        }
      }
    }
  }
  return [...new Set(problems)];
}

const server = await startServer();
const browser = await chromium.launch({ executablePath: CHROME, args: ["--no-sandbox"] });
let failures = 0;
try {
  for (const layout of LAYOUTS) {
    for (const screen of SCREENS) {
      const ctx = await browser.newContext({ viewport: layout.viewport, deviceScaleFactor: layout.scale });
      await ctx.addInitScript(([size, theme]) => {
        const s = JSON.parse(localStorage.getItem("teknote-demo-settings") || "null") || { vaultPath: "C:\\Users\\Weaver\\Documents\\TekNote Vault" };
        s.fontSize = size;
        s.theme = theme;
        localStorage.setItem("teknote-demo-settings", JSON.stringify(s));
      }, [layout.fontSize, screen.theme || "ember"]);
      const page = await ctx.newPage();
      const errors = [];
      page.on("console", (m) => { if (m.type() === "error") errors.push("console: " + m.text()); });
      page.on("pageerror", (e) => errors.push("page error: " + e.message));
      page.on("requestfailed", (r) => errors.push("request failed: " + r.url()));
      await page.goto(BASE + screen.url, { waitUntil: "networkidle" });
      const ready = await page.waitForSelector(screen.ready, { timeout: 10000 }).then(() => true, () => false);
      if (!ready) errors.push("screen never finished loading (" + screen.ready + ")");
      await page.evaluate(() => document.fonts.ready);
      await page.waitForTimeout(300);
      const problems = [...errors, ...(await page.evaluate(audit))];
      const tag = layout.name.padEnd(10) + " " + screen.name.padEnd(8);
      if (problems.length) {
        failures += problems.length;
        console.log("FAIL " + tag);
        for (const p of problems) console.log("     - " + p);
      } else console.log("ok   " + tag);
      const file = layout.shots ? screen.name + ".png" : screen.name + "-" + layout.name + ".png";
      if (screen.name === "sticky") {
        // Crop to the floating note with a margin, so the picture shows the sticky, not empty desktop.
        const b = await page.locator(".sticky-demo-frame").boundingBox();
        const m = 56;
        const clip = { x: Math.max(0, b.x - m), y: Math.max(0, b.y - m), width: b.width + 2 * m, height: b.height + 2 * m };
        await page.screenshot({ path: join(OUT, file), clip });
      } else if (layout.shots || screen.name === "main" || screen.name === "settings" || screen.name === "jungle") await page.screenshot({ path: join(OUT, file) });
      await ctx.close();
    }
  }
} finally {
  await browser.close();
  server.close();
}
console.log(failures ? "RESULT: FAIL (" + failures + " problems)" : "RESULT: PASS - no console errors, no clipped or overlapping elements");
process.exit(failures ? 1 : 0);
