import { useCallback, useEffect, useMemo, useState } from "react";
import EditorPane from "./components/EditorPane";
import PageList from "./components/PageList";
import Sidebar, { type View, viewKey } from "./components/Sidebar";
import { AboutDialog, ImportDialog, SettingsDialog, Welcome } from "./components/Dialogs";
import { Brand, Icon } from "./components/common";
import { getApi, type Api } from "./lib/api";
import { describeQuery, parseQuery } from "./lib/query";
import { applyTheme, normalizeSettings } from "./lib/theme";
import type { AppInfo, ConflictInfo, ListScope, PageSummary, SavedSearch, Settings, TagCount, TrashEntry, Tree } from "./lib/types";

type Dialog = null | "settings" | "about" | "import";
type Layout = "wide" | "medium" | "narrow";

function useLayout(fontSize: number): Layout {
  const calc = () => {
    const em = window.innerWidth / fontSize;
    return em >= 68 ? "wide" : em >= 42 ? "medium" : "narrow";
  };
  const [l, setL] = useState<Layout>(calc);
  useEffect(() => {
    const f = () => setL(calc());
    f();
    window.addEventListener("resize", f);
    return () => window.removeEventListener("resize", f);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [fontSize]);
  return l;
}

function viewTitle(v: View, searches: SavedSearch[]): string {
  switch (v.type) {
    case "inbox": return "Inbox";
    case "pinned": return "Pinned";
    case "stickies": return "Stickies";
    case "all": return "All pages";
    case "trash": return "Trash";
    case "conflicts": return "Conflicts";
    case "notebook": return v.name;
    case "section": return v.section;
    case "tag": return "#" + v.tag;
    case "search": return searches.find((s) => s.id === v.savedId)?.name ?? "Search";
  }
}

function scopeOf(v: View): ListScope | null {
  switch (v.type) {
    case "inbox": case "pinned": case "stickies": case "all": return { type: v.type };
    case "notebook": return { type: "notebook", name: v.name };
    case "section": return { type: "section", notebook: v.notebook, section: v.section };
    case "tag": return { type: "tag", tag: v.tag };
    default: return null;
  }
}

export default function App() {
  const [api, setApi] = useState<Api | null>(null);
  const [info, setInfo] = useState<AppInfo | null>(null);
  const [settings, setSettings] = useState<Settings>(normalizeSettings({}));
  const [tree, setTree] = useState<Tree>({ inbox: [], notebooks: [] });
  const [tags, setTags] = useState<TagCount[]>([]);
  const [searches, setSearches] = useState<SavedSearch[]>([]);
  const [trash, setTrash] = useState<TrashEntry[]>([]);
  const [conflicts, setConflicts] = useState<ConflictInfo[]>([]);
  const [view, setView] = useState<View>({ type: "inbox" });
  const [pages, setPages] = useState<PageSummary[]>([]);
  const [selected, setSelected] = useState<string | null>(null);
  const [query, setQuery] = useState("");
  const [dialog, setDialog] = useState<Dialog>(null);
  const [drawer, setDrawer] = useState(false);
  const [needVault, setNeedVault] = useState(false);
  const [tick, setTick] = useState(0);
  const layout = useLayout(settings.fontSize);
  const refresh = useCallback(() => setTick((t) => t + 1), []);

  useEffect(() => { void getApi().then(setApi); }, []);
  useEffect(() => { applyTheme(settings); }, [settings]);

  useEffect(() => {
    if (!api) return;
    void (async () => {
      const [i, s] = await Promise.all([api.appInfo(), api.getSettings()]);
      setInfo(i);
      setSettings(normalizeSettings(s));
      setNeedVault(!i.vaultPath);
      // Demo/screenshot helpers (browser mode only): ?page=<id>&dialog=settings
      if (!api.isDesktop) {
        const q = new URLSearchParams(location.search);
        const id = q.get("page");
        if (id) {
          setSelected(id);
          const pg = await api.readPage(id).catch(() => null);
          if (pg?.notebook && pg.section) setView({ type: "section", notebook: pg.notebook, section: pg.section });
        }
        const d = q.get("dialog");
        if (d === "settings" || d === "about" || d === "import") setDialog(d);
      }
    })();
  }, [api]);

  useEffect(() => {
    if (!api || needVault || !info) return;
    let alive = true;
    void (async () => {
      try {
        const [t, tg, ss, tr, cf] = await Promise.all([api.tree(), api.tags(), api.savedSearches(), api.listTrash(), api.conflicts()]);
        if (!alive) return;
        setTree(t); setTags(tg); setSearches(ss); setTrash(tr); setConflicts(cf);
        const sc = scopeOf(view);
        if (sc) setPages(await api.listPages(sc));
        else if (view.type === "search") setPages(await api.search(view.query));
        else setPages([]);
      } catch (e) {
        console.warn(e);
      }
    })();
    return () => { alive = false; };
  }, [api, needVault, info, view, tick]);

  useEffect(() => (api ? api.onVaultChanged(refresh) : undefined), [api, refresh]);
  useEffect(() => (api ? api.onOpenPage((id) => setSelected(id)) : undefined), [api]);

  useEffect(() => {
    const k = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && (e.key.toLowerCase() === "k" || (e.shiftKey && e.key.toLowerCase() === "f"))) {
        e.preventDefault();
        document.getElementById("search")?.focus();
      }
      if ((e.ctrlKey || e.metaKey) && !e.shiftKey && !e.altKey && e.key.toLowerCase() === "n") {
        e.preventDefault();
        void newPage();
      }
    };
    window.addEventListener("keydown", k);
    return () => window.removeEventListener("keydown", k);
  });

  const notebooksFlat = useMemo(() => tree.notebooks.filter((n) => !n.linked).map((n) => ({ name: n.name, sections: n.sections.map((s) => s.name) })), [tree]);

  const go = (v: View) => { setView(v); setDrawer(false); if (v.type !== "search") setQuery(""); };
  const open = (id: string) => { setSelected(id); setDrawer(false); };
  const newPage = async (parentId?: string) => {
    if (!api) return;
    const nb = view.type === "notebook" ? view.name : view.type === "section" ? view.notebook : null;
    const sec = view.type === "section" ? view.section : null;
    const p = await api.createPage({ title: "Untitled", notebook: nb, section: sec, parentId: parentId ?? null, body: "", tags: view.type === "tag" ? [view.tag] : [] });
    setSelected(p.id);
    refresh();
  };

  if (!api || !info) return <div className="splash"><Brand size="lg" /></div>;
  if (needVault) return <Welcome api={api} info={info} onOpened={async () => { setInfo(await api.appInfo()); setNeedVault(false); }} />;

  const showSidebar = layout === "wide" || drawer;
  const showList = layout !== "narrow" || !selected;
  const showEditor = layout !== "narrow" || !!selected;
  const chips = query.trim() ? describeQuery(parseQuery(query)) : [];

  return (
    <div className="app" data-layout={layout}>
      <header className="topbar glass">
        {layout !== "wide" && (
          <button className="icon-btn" onClick={() => setDrawer((d) => !d)} aria-label="Show library" title="Library"><Icon name="menu" /></button>
        )}
        <Brand />
        <form className="search" role="search" onSubmit={(e) => { e.preventDefault(); if (query.trim()) go({ type: "search", query: query.trim() }); }}>
          <Icon name="search" />
          <input id="search" value={query} placeholder="Search notes…  tag:ark  is:sticky  -draft" aria-label="Search" onChange={(e) => {
            setQuery(e.target.value);
            if (e.target.value.trim()) { setView({ type: "search", query: e.target.value.trim() }); }
          }} />
        </form>
        <div className="top-actions">
          <button className="btn small" onClick={() => void newPage()} title="New page (Ctrl+N)"><Icon name="page" /><span className="btn-label">New page</span></button>
          <button className="btn ghost small" onClick={async () => { await api.newSticky(); refresh(); }} title={"New sticky (" + settings.hotkey + ")"}><Icon name="sticky" /><span className="btn-label">Sticky</span></button>
          <button className="icon-btn" onClick={() => setDialog("import")} aria-label="Import" title="Import"><Icon name="import" /></button>
          <button className="icon-btn" onClick={() => setDialog("settings")} aria-label="Settings" title="Settings"><Icon name="settings" /></button>
          <button className="icon-btn" onClick={() => setDialog("about")} aria-label="About" title="About"><Icon name="info" /></button>
        </div>
      </header>
      {chips.length > 0 && (
        <div className="chips-bar" aria-label="Search filters">{chips.map((c, i) => <span key={i} className="chip">{c}</span>)}</div>
      )}
      <main className="body">
        {showSidebar && (
          <>
            {layout !== "wide" && <div className="drawer-backdrop" onClick={() => setDrawer(false)} />}
            <div className={layout === "wide" ? "side-slot" : "drawer"}>
              <Sidebar tree={tree} tags={tags} searches={searches} view={view} selectedId={selected} trashCount={trash.length} conflictCount={conflicts.length}
                onView={go} onOpenPage={open}
                onNewNotebook={async (n) => { await api.createNotebook(n); refresh(); }}
                onNewSection={async (nb, n) => { await api.createSection(nb, n); refresh(); }}
                onDeleteSearch={async (id) => { await api.deleteSearch(id); if (view.type === "search" && view.savedId === id) go({ type: "inbox" }); refresh(); }} />
            </div>
          </>
        )}
        {showList && (
          <PageList key={viewKey(view)} title={viewTitle(view, searches)} subtitle={view.type === "trash" ? undefined : pages.length + (pages.length === 1 ? " note" : " notes")}
            pages={pages} selectedId={selected} onOpen={open}
            onNewPage={["trash", "conflicts", "search"].includes(view.type) ? undefined : () => void newPage()}
            onSaveSearch={view.type === "search" && !view.savedId ? async () => { const s = await api.saveSearch(view.query, view.query); go({ type: "search", query: s.query, savedId: s.id }); refresh(); } : undefined}
            trash={view.type === "trash" ? trash : undefined}
            onRestore={async (id) => { await api.restoreTrash(id); refresh(); }}
            onEmptyTrash={view.type === "trash" ? async () => { if (confirm("Delete everything in Trash for good?")) { await api.emptyTrash(); refresh(); } } : undefined}
            conflicts={view.type === "conflicts" ? conflicts : undefined} />
        )}
        {showEditor && (selected ? (
          <EditorPane api={api} pageId={selected} notebooks={notebooksFlat} onChanged={refresh} onOpenPage={open}
            onTrashed={() => { setSelected(null); refresh(); }} onBack={layout === "narrow" ? () => setSelected(null) : undefined}
            onNewSubpage={(id) => void newPage(id)} />
        ) : (
          <section className="editor glass empty-editor">
            <div>
              <Brand size="lg" />
              <p className="muted">Pick a note, or start a new one.</p>
              <p className="muted small">Ctrl+N new page · {settings.hotkey} new sticky anywhere · Ctrl+K search</p>
            </div>
          </section>
        ))}
      </main>
      {dialog === "settings" && <SettingsDialog api={api} info={info} settings={settings} onChange={setSettings} onClose={() => setDialog(null)} onSwitchVault={() => { setDialog(null); setNeedVault(true); }} />}
      {dialog === "about" && <AboutDialog api={api} info={info} onClose={() => setDialog(null)} />}
      {dialog === "import" && <ImportDialog api={api} onClose={() => setDialog(null)} onDone={refresh} />}
    </div>
  );
}
