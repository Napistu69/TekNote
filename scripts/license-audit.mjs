#!/usr/bin/env node
// License audit for TekNote: every npm package and every Rust crate must be under a
// permissive open-source license. Fails on GPL/AGPL/LGPL or anything unknown.
// MPL-2.0 is allowed (file-level copyleft, fine to link) but listed so NOTICE can name it.
// Usage: node scripts/license-audit.mjs   (exit 0 = clean, 1 = problem)
import { readFileSync, writeFileSync, mkdirSync } from "node:fs";
import { execFileSync } from "node:child_process";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const PERMISSIVE = new Set([
  "MIT", "MIT-0", "Apache-2.0", "BSD-2-Clause", "BSD-3-Clause", "0BSD", "ISC", "Zlib", "Unlicense",
  "CC0-1.0", "BSL-1.0", "Unicode-3.0", "Unicode-DFS-2016", "CDLA-Permissive-2.0", "Python-2.0", "BlueOak-1.0.0", "CC-BY-4.0",
]);
const WEAK = new Set(["MPL-2.0"]);
const COPYLEFT = /\b(A?GPL|LGPL)/i;

/** Pick the most permissive way to take an SPDX expression: "ok", "mpl", "copyleft" or "unknown". */
export function classify(expr) {
  if (!expr) return "unknown";
  const e = expr.replace(/\//g, " OR ").replace(/[()]/g, " ").replace(/\s+/g, " ").trim();
  const rank = { ok: 0, mpl: 1, unknown: 2, copyleft: 3 };
  let best = "copyleft";
  for (const alt of e.split(/ OR /i)) {
    let worst = "ok";
    for (let id of alt.split(/ AND /i)) {
      id = id.replace(/ WITH .*/i, "").trim().replace(/\+$/, "");
      const c = PERMISSIVE.has(id) ? "ok" : WEAK.has(id) ? "mpl" : COPYLEFT.test(id) ? "copyleft" : "unknown";
      if (rank[c] > rank[worst]) worst = c;
    }
    if (rank[worst] < rank[best]) best = worst;
  }
  return best;
}

function npmPackages() {
  const lock = JSON.parse(readFileSync(join(root, "package-lock.json"), "utf8"));
  const out = [];
  for (const [path, info] of Object.entries(lock.packages)) {
    if (!path) continue;
    const name = info.name ?? path.split("node_modules/").pop();
    let license = info.license;
    if (!license) {
      try { const pj = JSON.parse(readFileSync(join(root, path, "package.json"), "utf8")); license = pj.license ?? pj.licenses?.map((l) => l.type ?? l).join(" OR "); } catch {}
    }
    if (typeof license === "object" && license) license = license.type;
    out.push({ eco: "npm", name, version: info.version, license, shipped: !info.dev && !info.optional });
  }
  return out;
}

function cargoPackages() {
  const run = (extra) => JSON.parse(execFileSync("cargo", ["metadata", "--format-version", "1", "--locked", ...extra], { cwd: root, maxBuffer: 1 << 28 }).toString());
  const all = run([]);
  const shipped = new Set();
  for (const target of ["x86_64-pc-windows-msvc", "x86_64-unknown-linux-gnu", "aarch64-apple-darwin"]) {
    const m = run(["--filter-platform", target]);
    const nodes = new Map(m.resolve.nodes.map((n) => [n.id, n]));
    const names = new Map(m.packages.map((p) => [p.id, p]));
    const rootId = m.packages.find((p) => p.name === "teknote").id;
    const stack = [rootId];
    const seen = new Set();
    while (stack.length) {
      const id = stack.pop();
      if (seen.has(id)) continue;
      seen.add(id);
      for (const d of nodes.get(id).deps) if (d.dep_kinds.some((k) => k.kind === null)) stack.push(d.pkg);
    }
    for (const id of seen) { const p = names.get(id); shipped.add(p.name + "@" + p.version); }
  }
  return all.packages
    .filter((p) => p.source || !["teknote", "teknote-core"].includes(p.name))
    .map((p) => ({ eco: "cargo", name: p.name, version: p.version, license: p.license ?? (p.license_file ? "file:" + p.license_file : undefined), shipped: shipped.has(p.name + "@" + p.version) }));
}

const pkgs = [...npmPackages(), ...cargoPackages()].map((p) => ({ ...p, class: classify(p.license) }));
const bad = pkgs.filter((p) => p.class === "copyleft" || p.class === "unknown");
const mpl = pkgs.filter((p) => p.class === "mpl");
const counts = {};
for (const p of pkgs) counts[p.license ?? "(none)"] = (counts[p.license ?? "(none)"] ?? 0) + 1;

const lines = [];
lines.push("TekNote license audit", "");
for (const eco of ["npm", "cargo"]) {
  const e = pkgs.filter((p) => p.eco === eco);
  lines.push(eco + ": " + e.length + " packages (" + e.filter((p) => p.shipped).length + " shipped in the app)");
}
lines.push("", "GPL/AGPL/LGPL or unknown: " + bad.length);
for (const p of bad) lines.push("  " + p.eco + " " + p.name + "@" + p.version + "  " + (p.license ?? "(no license field)") + (p.shipped ? "  [shipped]" : "  [build/dev only]"));
lines.push("", "MPL-2.0 (allowed, listed in NOTICE): " + mpl.length);
for (const p of mpl) lines.push("  " + p.eco + " " + p.name + "@" + p.version + "  " + p.license + (p.shipped ? "  [shipped]" : "  [build/dev only]"));
lines.push("", "License expressions seen:");
for (const [l, n] of Object.entries(counts).sort((a, b) => b[1] - a[1])) lines.push("  " + String(n).padStart(4) + "  " + l);
lines.push("", bad.length ? "RESULT: FAIL" : "RESULT: PASS - zero GPL/AGPL/LGPL, zero unknown");
const text = lines.join("\n");
console.log(text);
mkdirSync(join(root, "docs"), { recursive: true });
writeFileSync(join(root, "docs", "license-audit.txt"), text + "\n");
process.exit(bad.length ? 1 : 0);
