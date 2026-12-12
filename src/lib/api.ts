// One API for the UI. Inside the desktop app it calls the Rust core; in a plain browser
// (screenshots, UI work) it uses an in-memory demo vault. Nothing here touches the network.
import type {
  AppInfo, ConflictInfo, ImportReport, ListScope, MdImportOptions, NewPage, PageFull, PageSummary, SaveOutcome,
  SaveRequest, SavedSearch, Settings, StickyWindow, SyncStats, TagCount, TrashEntry, Tree, VaultInfo,
} from "./types";

export interface Api {
  isDesktop: boolean;
  appInfo(): Promise<AppInfo>;
  getSettings(): Promise<Settings>;
  setSettings(settings: Settings): Promise<string | null>;
  openVault(path: string, create: boolean): Promise<VaultInfo>;
  pickFolder(title: string): Promise<string | null>;
  pickFile(title: string, extensions?: string[]): Promise<string | null>;
  tree(): Promise<Tree>;
  listPages(scope: ListScope): Promise<PageSummary[]>;
  readPage(id: string): Promise<PageFull>;
  pageDir(id: string): Promise<string>;
  assetUrl(dir: string, rel: string): string;
  createPage(page: NewPage): Promise<PageFull>;
  savePage(req: SaveRequest): Promise<SaveOutcome>;
  createNotebook(name: string): Promise<string>;
  createSection(notebook: string, name: string): Promise<string>;
  trashPage(id: string): Promise<TrashEntry>;
  listTrash(): Promise<TrashEntry[]>;
  restoreTrash(trashId: string): Promise<string>;
  emptyTrash(): Promise<number>;
  search(query: string, limit?: number): Promise<PageSummary[]>;
  savedSearches(): Promise<SavedSearch[]>;
  saveSearch(name: string, query: string): Promise<SavedSearch>;
  deleteSearch(id: string): Promise<void>;
  tags(): Promise<TagCount[]>;
  conflicts(): Promise<ConflictInfo[]>;
  rebuildIndex(): Promise<SyncStats>;
  resolveLink(target: string): Promise<string | null>;
  saveAttachment(pageId: string, fileName: string, dataBase64: string): Promise<string>;
  attachPath(pageId: string, path: string): Promise<string>;
  importMarkdown(path: string, options: MdImportOptions): Promise<ImportReport>;
  defaultPlumPath(): Promise<string | null>;
  importPlum(path: string, includeDeleted: boolean): Promise<ImportReport>;
  newSticky(color?: string | null): Promise<PageFull>;
  openSticky(id: string): Promise<void>;
  stickyWindows(): Promise<StickyWindow[]>;
  setStickyWindow(window: StickyWindow): Promise<void>;
  promoteSticky(id: string, notebook: string, section: string | null): Promise<PageFull>;
  demoteToSticky(id: string): Promise<PageFull>;
  showMain(pageId?: string | null): Promise<void>;
  openUrl(url: string): Promise<void>;
  onVaultChanged(cb: () => void): () => void;
  onOpenPage(cb: (id: string) => void): () => void;
}

export function isTauri(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

async function makeTauriApi(): Promise<Api> {
  const { invoke, convertFileSrc } = await import("@tauri-apps/api/core");
  const { listen } = await import("@tauri-apps/api/event");
  const dialog = await import("@tauri-apps/plugin-dialog");
  const opener = await import("@tauri-apps/plugin-opener");
  const sub = (event: string, cb: (payload: unknown) => void) => {
    let un: (() => void) | null = null;
    let dead = false;
    listen(event, (e) => cb(e.payload)).then((u) => (dead ? u() : (un = u)));
    return () => {
      dead = true;
      un?.();
    };
  };
  const join = (dir: string, rel: string) => {
    const sep = dir.includes("\\") ? "\\" : "/";
    const parts = dir.split(/[\\/]/);
    for (const p of rel.split("/")) {
      if (p === "..") parts.pop();
      else if (p && p !== ".") parts.push(decodeURIComponent(p));
    }
    return parts.join(sep);
  };
  return {
    isDesktop: true,
    appInfo: () => invoke("app_info"),
    getSettings: () => invoke("get_settings"),
    setSettings: (settings) => invoke("set_settings", { settings }),
    openVault: (path, create) => invoke("open_vault", { path, create }),
    pickFolder: async (title) => {
      const r = await dialog.open({ directory: true, multiple: false, title });
      return typeof r === "string" ? r : null;
    },
    pickFile: async (title, extensions) => {
      const r = await dialog.open({ directory: false, multiple: false, title, filters: extensions ? [{ name: "Files", extensions }] : undefined });
      return typeof r === "string" ? r : null;
    },
    tree: () => invoke("tree"),
    listPages: (scope) => invoke("list_pages", { scope }),
    readPage: (id) => invoke("read_page", { id }),
    pageDir: (id) => invoke("page_dir", { id }),
    assetUrl: (dir, rel) => (/^(https?:|data:|blob:)/.test(rel) ? rel : convertFileSrc(join(dir, rel))),
    createPage: (page) => invoke("create_page", { page }),
    savePage: (req) => invoke("save_page", { req }),
    createNotebook: (name) => invoke("create_notebook", { name }),
    createSection: (notebook, name) => invoke("create_section", { notebook, name }),
    trashPage: (id) => invoke("trash_page", { id }),
    listTrash: () => invoke("list_trash"),
    restoreTrash: (trashId) => invoke("restore_trash", { trashId }),
    emptyTrash: () => invoke("empty_trash"),
    search: (query, limit) => invoke("search", { query, limit: limit ?? 200 }),
    savedSearches: () => invoke("saved_searches"),
    saveSearch: (name, query) => invoke("save_search", { name, query }),
    deleteSearch: (id) => invoke("delete_search", { id }),
    tags: () => invoke("tags"),
    conflicts: () => invoke("conflicts"),
    rebuildIndex: () => invoke("rebuild_index"),
    resolveLink: (target) => invoke("resolve_link", { target }),
    saveAttachment: (pageId, fileName, dataBase64) => invoke("save_attachment", { pageId, fileName, dataBase64 }),
    attachPath: (pageId, path) => invoke("attach_path", { pageId, path }),
    importMarkdown: (path, options) => invoke("import_markdown", { path, options }),
    defaultPlumPath: () => invoke("default_plum_path"),
    importPlum: (path, includeDeleted) => invoke("import_plum_db", { path, includeDeleted }),
    newSticky: (color) => invoke("new_sticky", { color: color ?? null }),
    openSticky: (id) => invoke("open_sticky", { id }),
    stickyWindows: () => invoke("sticky_windows"),
    setStickyWindow: (window) => invoke("set_sticky_window", { window }),
    promoteSticky: (id, notebook, section) => invoke("promote_sticky", { id, notebook, section }),
    demoteToSticky: (id) => invoke("demote_to_sticky", { id }),
    showMain: (pageId) => invoke("show_main", { pageId: pageId ?? null }),
    openUrl: (url) => opener.openUrl(url),
    onVaultChanged: (cb) => sub("vault-changed", () => cb()),
    onOpenPage: (cb) => sub("open-page", (p) => cb(String(p))),
  };
}

let apiPromise: Promise<Api> | null = null;
export function getApi(): Promise<Api> {
  if (!apiPromise) apiPromise = isTauri() ? makeTauriApi() : import("./mock").then((m) => m.createMockApi());
  return apiPromise;
}
