// In-memory demo vault for browser mode (screenshots and UI work). Mirrors the Rust behaviour closely
// enough to exercise every screen; the real logic and its tests live in crates/teknote-core.
import type { Api } from "./api";
import { parseQuery } from "./query";
import { DEFAULT_SETTINGS, normalizeSettings } from "./theme";
import type { PageFull, PageNode, PageSummary, SavedSearch, Settings, StickyWindow, TrashEntry, Tree } from "./types";

const day = (d: number, h = 9) => `2026-12-${String(d).padStart(2, "0")}T${String(h).padStart(2, "0")}:03:11-05:00`;

const CHART = "data:image/svg+xml;utf8," + encodeURIComponent('<svg xmlns="http://www.w3.org/2000/svg" width="560" height="200" viewBox="0 0 560 200"><rect width="560" height="200" rx="16" fill="#2a140e"/><g fill="#D9A441"><rect x="40" y="110" width="50" height="60" rx="6"/><rect x="120" y="70" width="50" height="100" rx="6"/><rect x="200" y="40" width="50" height="130" rx="6"/></g><g fill="#E5573B"><rect x="280" y="90" width="50" height="80" rx="6"/><rect x="360" y="55" width="50" height="115" rx="6"/><rect x="440" y="25" width="50" height="145" rx="6"/></g></svg>');

interface Rec extends PageFull {}
function rec(p: Partial<Rec> & { id: string; title: string; path: string; body: string }): Rec {
  return {
    kind: "page", notebook: null, section: null, parentPath: null, created: day(3), updated: day(10), tags: [], color: null,
    pinned: false, readonly: false, preview: p.body.replace(/[#>*_\-[\]|]/g, " ").replace(/\s+/g, " ").trim().slice(0, 160),
    hash: "h" + Math.random().toString(36).slice(2), sourceUrl: null, ...p,
  };
}

function seed(): Rec[] {
  return [
    rec({ id: "01JF3Y8ZQ9K0M7R6N2V4T8XCDE", title: "Stat calculator", path: "Notebooks/ARK/Breeding/Stat calculator.md", notebook: "ARK", section: "Breeding", tags: ["ark", "breeding"], pinned: true, updated: day(11, 9),
      body: "# Stat calculator\n\nTrack **mutation stacks** per line and keep the clean stats in one place. See [[Taming food]] for kibble.\n\n## Checklist\n\n- [x] Rex line: 2 HP mutations\n- [x] Giga egg incubator ready\n- [ ] Merge melee 54 + HP 51\n\n## Current best\n\n| Creature | HP | Melee | Mutations |\n| --- | --- | --- | --- |\n| Rex | 51 | 54 | 2 / 20 |\n| Therizino | 47 | 49 | 0 / 20 |\n\n![Mutation trend](attachments/3fa1c9d2-chart.png)\n\n" + "\u0060\u0060\u0060" + "text\nformula: base * (1 + 0.1 * points)\n" + "\u0060\u0060\u0060" + "\n\n> Patience is the stat that never caps.\n" }),
    rec({ id: "01JF3Y8ZQ9K0M7R6N2V4T8XCDF", title: "Mutation notes", path: "Notebooks/ARK/Breeding/Stat calculator/Mutation notes.md", notebook: "ARK", section: "Breeding", parentPath: "Notebooks/ARK/Breeding/Stat calculator.md", tags: ["ark"], updated: day(10, 14), body: "Mutations roll at 2.5% per parent. Keep #ark notes tidy.\n" }),
    rec({ id: "01JF3Y8ZQ9K0M7R6N2V4T8XCDG", title: "Taming food", path: "Notebooks/ARK/Taming/Taming food.md", notebook: "ARK", section: "Taming", tags: ["ark", "taming"], updated: day(9, 16), body: "## Kibble table\n\n- Raptor: simple kibble\n- Argentavis: regular kibble\n- Quetzal: exceptional kibble\n" }),
    rec({ id: "01JF3Y8ZQ9K0M7R6N2V4T8XCDH", title: "TekNote roadmap", path: "Notebooks/TekTribe/Tools/TekNote roadmap.md", notebook: "TekTribe", section: "Tools", tags: ["project/tektribe", "roadmap"], pinned: true, updated: day(11, 20),
      body: "# TekNote roadmap\n\n1. **v0.1** Vault and Stickies\n2. **v0.2** Capture and Import (ENEX, clipper, OCR)\n3. **v0.3** Canvas, Ink and Platforms\n\nNo accounts. No telemetry. Plain files forever.\n" }),
    rec({ id: "01JF3Y8ZQ9K0M7R6N2V4T8XCDJ", title: "Open Source Tribe Tools", path: "Notebooks/TekTribe/Tools/Open Source Tribe Tools.md", notebook: "TekTribe", section: "Tools", tags: ["project/tektribe"], updated: day(8, 11), body: "TekGrab, TekShift, TekLedger, TekNote. Listed on [overseer.ae](https://overseer.ae).\n" }),
    rec({ id: "01JF3Y8ZQ9K0M7R6N2V4T8XCDK", title: "Mantra practice", path: "Notebooks/Practice/Daily/Mantra practice.md", notebook: "Practice", section: "Daily", tags: ["practice"], updated: day(7, 6), body: "Morning: 108 repetitions. Evening: silence and breath.\n" }),
    rec({ id: "01JF3Y8ZQ9K0M7R6N2V4T8XCDM", title: "Call the vet", path: "Inbox/2026-12-11 0903 sticky.md", notebook: "Inbox", kind: "sticky", color: "yellow", updated: day(11, 9), body: "Call the vet\nTuesday 10am: dodo check-up\n" }),
    rec({ id: "01JF3Y8ZQ9K0M7R6N2V4T8XCDN", title: "Quick idea", path: "Inbox/2026-12-11 1012 sticky.md", notebook: "Inbox", kind: "sticky", color: "pink", updated: day(11, 10), body: "Quick idea\nShared Ember glass kit for TekSheet + TekDoc\n" }),
    rec({ id: "01JF3Y8ZQ9K0M7R6N2V4T8XCDP", title: "Groceries", path: "Inbox/2026-12-10 1830 sticky.md", notebook: "Inbox", kind: "sticky", color: "green", updated: day(10, 18), tags: ["home"], body: "Groceries\n- [ ] oats\n- [ ] dates\n- [x] ghee\n" }),
    rec({ id: "01JF3Y8ZQ9K0M7R6N2V4T8XCDQ", title: "Reading list", path: "Inbox/Reading list.md", notebook: "Inbox", tags: ["reading"], updated: day(6, 21), body: "- The Emerald Tablets\n- Vigyan Bhairav Tantra\n" }),
  ];
}

export function createMockApi(): Api {
  let pages = seed();
  const notebooks = new Map<string, Set<string>>([["ARK", new Set(["Breeding", "Taming"])], ["TekTribe", new Set(["Tools", "Ideas"])], ["Practice", new Set(["Daily"])]]);
  let searches: SavedSearch[] = [
    { id: "s1", name: "ARK breeding", query: "tag:ark section:Breeding" },
    { id: "s2", name: "Open stickies", query: "is:sticky" },
    { id: "s3", name: "Tribe projects", query: "tag:project -tag:archive" },
  ];
  let trash: TrashEntry[] = [{ trashId: "20261209-old", originalPath: "Inbox/Old draft.md", title: "Old draft", deletedAt: day(9, 12), storedPath: ".trash/20261209-old/Old draft.md" }];
  let settings: Settings = normalizeSettings(JSON.parse(localStorage.getItem("teknote-demo-settings") || "null") ?? { ...DEFAULT_SETTINGS, vaultPath: "C:\\Users\\Weaver\\Documents\\TekNote Vault" });
  const windows = new Map<string, StickyWindow>();
  const summary = (p: Rec): PageSummary => {
    const { body: _b, hash: _h, sourceUrl: _s, ...s } = p;
    return s;
  };
  const delay = <T,>(v: T) => new Promise<T>((r) => setTimeout(() => r(structuredClone(v)), 0));
  const node = (p: Rec, all: Rec[]): PageNode => ({ id: p.id, title: p.title, kind: p.kind, path: p.path, children: all.filter((c) => c.parentPath === p.path).map((c) => node(c, all)) });
  const roots = (list: Rec[]) => list.filter((p) => !p.parentPath || !list.some((x) => x.path === p.parentPath)).sort((a, b) => a.title.localeCompare(b.title));
  const find = (id: string) => {
    const p = pages.find((x) => x.id === id);
    if (!p) throw new Error("page not found");
    return p;
  };
  const now = () => new Date().toISOString();
  const nid = () => "01JFDEMO" + Math.random().toString(36).slice(2, 12).toUpperCase().padEnd(18, "0");

  const matches = (p: Rec, q: string) => {
    const pq = parseQuery(q);
    const hay = (p.title + " " + p.body + " " + p.tags.join(" ")).toLowerCase();
    if (!pq.terms.every((t) => hay.includes(t.toLowerCase()))) return false;
    if (!pq.phrases.every((t) => hay.includes(t.toLowerCase()))) return false;
    if (pq.exclude.some((t) => hay.includes(t.toLowerCase()))) return false;
    return pq.filters.every((f) => {
      const v = f.value.toLowerCase();
      let ok = true;
      if (f.key === "tag") ok = p.tags.some((t) => t.toLowerCase() === v || t.toLowerCase().startsWith(v + "/"));
      else if (f.key === "notebook") ok = (p.notebook ?? "").toLowerCase() === v;
      else if (f.key === "section") ok = (p.section ?? "").toLowerCase() === v;
      else if (f.key === "kind") ok = p.kind === v;
      else if (f.key === "pinned") ok = p.pinned;
      else if (f.key === "has") ok = v.startsWith("attach") ? /\]\((?!https?:)[^)]+\.\w{2,5}\)/.test(p.body) : true;
      return f.negate ? !ok : ok;
    });
  };

  const api: Api = {
    isDesktop: false,
    appInfo: () => delay({ version: "0.1.0", platform: "browser-demo", vaultPath: settings.vaultPath, vaultName: "TekNote Vault", defaultVaultPath: "C:\\Users\\Weaver\\Documents\\TekNote Vault", hotkeyError: null }),
    getSettings: () => delay(settings),
    setSettings: async (s) => {
      settings = normalizeSettings(s);
      localStorage.setItem("teknote-demo-settings", JSON.stringify(settings));
      return null;
    },
    openVault: async (path) => ({ path, name: "TekNote Vault", id: "demo", rebuilt: false, pages: pages.length }),
    pickFolder: async () => "C:\\Users\\Weaver\\Documents\\Obsidian Vault",
    pickFile: async () => null,
    tree: async (): Promise<Tree> => {
      const nbs = new Map(notebooks);
      for (const p of pages) if (p.notebook && p.notebook !== "Inbox") {
        if (!nbs.has(p.notebook)) nbs.set(p.notebook, new Set());
        if (p.section) nbs.get(p.notebook)!.add(p.section);
      }
      return structuredClone({
        inbox: roots(pages.filter((p) => p.notebook === "Inbox")).map((p) => node(p, pages)),
        notebooks: [...nbs.keys()].sort().map((name) => {
          const inNb = pages.filter((p) => p.notebook === name);
          return {
            name, linked: false,
            pages: roots(inNb.filter((p) => !p.section)).map((p) => node(p, pages)),
            sections: [...nbs.get(name)!].sort().map((s) => ({ name: s, pages: roots(inNb.filter((p) => p.section === s)).map((p) => node(p, pages)) })),
          };
        }),
      });
    },
    listPages: async (scope) => {
      let l = pages;
      if (scope.type === "inbox") l = pages.filter((p) => p.notebook === "Inbox");
      else if (scope.type === "notebook") l = pages.filter((p) => p.notebook === scope.name);
      else if (scope.type === "section") l = pages.filter((p) => p.notebook === scope.notebook && p.section === scope.section);
      else if (scope.type === "tag") l = pages.filter((p) => p.tags.some((t) => t === scope.tag || t.startsWith(scope.tag + "/")));
      else if (scope.type === "pinned") l = pages.filter((p) => p.pinned);
      else if (scope.type === "stickies") l = pages.filter((p) => p.kind === "sticky");
      return delay([...l].sort((a, b) => b.updated.localeCompare(a.updated)).map(summary));
    },
    readPage: async (id) => delay(find(id)),
    pageDir: async () => "demo",
    assetUrl: (_dir, rel) => (rel.endsWith("chart.png") ? CHART : rel),
    createPage: async (np) => {
      const p = rec({ id: nid(), title: np.title || "Untitled", body: np.body, tags: np.tags, notebook: np.notebook ?? "Inbox", section: np.section ?? null, created: now(), updated: now(),
        path: (np.notebook ? "Notebooks/" + np.notebook + "/" + (np.section ? np.section + "/" : "") : "Inbox/") + (np.title || "Untitled") + ".md" });
      if (np.parentId) {
        const parent = find(np.parentId);
        p.notebook = parent.notebook; p.section = parent.section; p.parentPath = parent.path;
        p.path = parent.path.replace(/\.md$/, "/") + p.title + ".md";
      }
      pages.push(p);
      return delay(p);
    },
    savePage: async (req) => {
      const p = find(req.id);
      p.body = req.body;
      if (req.title) p.title = req.title;
      else if (p.kind === "sticky") p.title = req.body.split("\n").find((l) => l.trim())?.replace(/^#+\s*/, "").slice(0, 80) || "Sticky note";
      if (req.tags) p.tags = req.tags;
      if (req.color) p.color = req.color;
      if (req.pinned != null) p.pinned = req.pinned;
      p.updated = now();
      p.hash = "h" + Math.random().toString(36).slice(2);
      p.preview = req.body.replace(/\s+/g, " ").slice(0, 160);
      return delay({ page: p, conflictCopy: null });
    },
    createNotebook: async (name) => { notebooks.set(name, new Set()); return name; },
    createSection: async (nb, name) => { (notebooks.get(nb) ?? notebooks.set(nb, new Set()).get(nb)!).add(name); return name; },
    trashPage: async (id) => {
      const p = find(id);
      pages = pages.filter((x) => x.id !== id && x.parentPath !== p.path);
      const e = { trashId: "t" + Date.now(), originalPath: p.path, title: p.title, deletedAt: now(), storedPath: ".trash/x/" + p.title + ".md" };
      trash.push(e);
      return e;
    },
    listTrash: () => delay(trash),
    restoreTrash: async (id) => { trash = trash.filter((t) => t.trashId !== id); return ""; },
    emptyTrash: async () => { const n = trash.length; trash = []; return n; },
    search: async (q) => delay(pages.filter((p) => matches(p, q)).map((p) => ({ ...summary(p), snippet: p.preview.slice(0, 90) }))),
    savedSearches: () => delay(searches),
    saveSearch: async (name, query) => { const s = { id: "s" + Date.now(), name, query }; searches.push(s); return s; },
    deleteSearch: async (id) => { searches = searches.filter((s) => s.id !== id); },
    tags: async () => {
      const m = new Map<string, number>();
      for (const p of pages) for (const t of p.tags) m.set(t, (m.get(t) ?? 0) + 1);
      return [...m.entries()].sort((a, b) => a[0].localeCompare(b[0])).map(([tag, count]) => ({ tag, count }));
    },
    conflicts: async () => [],
    rebuildIndex: async () => ({ changed: [], removed: [], conflicts: 0, total: pages.length }),
    resolveLink: async (t) => pages.find((p) => p.title.toLowerCase() === t.toLowerCase())?.id ?? null,
    saveAttachment: async (_id, name) => "attachments/demo-" + name,
    attachPath: async (_id, path) => "attachments/" + path.split(/[\\/]/).pop(),
    importMarkdown: async (path, o) => ({ source: path, pagesImported: 42, filesCopied: 7, skipped: 0, wikilinks: 18, embeds: 5, tags: 23, warnings: o.mode === "link" ? ["indexed in place (read-only in v0.1)"] : [], reportPath: "Inbox/Import report 2026-12-11 2103.md" }),
    defaultPlumPath: async () => "C:\\Users\\Weaver\\AppData\\Local\\Packages\\Microsoft.MicrosoftStickyNotes_8wekyb3d8bbwe\\LocalState",
    importPlum: async (path) => ({ source: path + "\\plum.sqlite", pagesImported: 12, filesCopied: 0, skipped: 0, wikilinks: 0, embeds: 0, tags: 0, warnings: [], reportPath: "Inbox/Import report 2026-12-11 2104.md" }),
    newSticky: async (color) => {
      const p = rec({ id: nid(), title: "Sticky note", path: "Inbox/new sticky.md", notebook: "Inbox", kind: "sticky", color: color ?? "yellow", body: "", created: now(), updated: now() });
      pages.push(p);
      return delay(p);
    },
    openSticky: async (id) => { location.hash = "#/sticky/" + id; },
    stickyWindows: async () => pages.filter((p) => p.kind === "sticky").map((p) => windows.get(p.id) ?? { id: p.id, x: null, y: null, width: 280, height: 260, open: true, onTop: true, collapsed: false, opacity: 1 }),
    setStickyWindow: async (w) => { windows.set(w.id, w); },
    promoteSticky: async (id, nb, sec) => {
      const p = find(id);
      Object.assign(p, { kind: "page", notebook: nb, section: sec, path: "Notebooks/" + nb + "/" + (sec ? sec + "/" : "") + p.title + ".md" });
      return delay(p);
    },
    demoteToSticky: async (id) => { const p = find(id); Object.assign(p, { kind: "sticky", notebook: "Inbox", section: null, color: p.color ?? "yellow" }); return delay(p); },
    showMain: async () => { location.hash = ""; },
    openUrl: async (url) => { window.open(url, "_blank", "noopener"); },
    onVaultChanged: () => () => {},
    onOpenPage: () => () => {},
  };
  return api;
}
