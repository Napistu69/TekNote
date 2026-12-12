// Mirrors crates/teknote-core/src/model.rs (serde camelCase).
export type Kind = "page" | "sticky" | "canvas";
export const STICKY_COLORS = ["yellow", "pink", "blue", "green", "purple", "gray", "charcoal"] as const;
export type StickyColor = (typeof STICKY_COLORS)[number];

export interface PageSummary {
  id: string;
  path: string;
  title: string;
  kind: Kind;
  notebook: string | null;
  section: string | null;
  parentPath: string | null;
  created: string;
  updated: string;
  tags: string[];
  color: string | null;
  pinned: boolean;
  readonly: boolean;
  preview: string;
  snippet?: string | null;
}
export interface PageFull extends PageSummary {
  body: string;
  hash: string;
  sourceUrl: string | null;
}
export interface NewPage { title: string; notebook?: string | null; section?: string | null; parentId?: string | null; body: string; tags: string[] }
export interface SaveRequest { id: string; body: string; title?: string | null; tags?: string[] | null; color?: string | null; pinned?: boolean | null; baseHash?: string | null }
export interface SaveOutcome { page: PageFull; conflictCopy: string | null }
export interface PageNode { id: string; title: string; kind: Kind; path: string; children: PageNode[] }
export interface SectionNode { name: string; pages: PageNode[] }
export interface NotebookNode { name: string; linked: boolean; pages: PageNode[]; sections: SectionNode[] }
export interface Tree { inbox: PageNode[]; notebooks: NotebookNode[] }
export interface TagCount { tag: string; count: number }
export interface SavedSearch { id: string; name: string; query: string }
export interface TrashEntry { trashId: string; originalPath: string; title: string; deletedAt: string; storedPath: string }
export interface ConflictInfo { path: string; original: string | null; pattern: string }
export interface StickyWindow { id: string; x: number | null; y: number | null; width: number; height: number; open: boolean; onTop: boolean; collapsed: boolean; opacity: number }
export interface ImportReport { source: string; pagesImported: number; filesCopied: number; skipped: number; wikilinks: number; embeds: number; tags: number; warnings: string[]; reportPath: string | null }
export interface SyncStats { changed: string[]; removed: string[]; conflicts: number; total: number }
export type ListScope =
  | { type: "all" } | { type: "inbox" } | { type: "pinned" } | { type: "recent" } | { type: "stickies" }
  | { type: "notebook"; name: string } | { type: "section"; notebook: string; section: string } | { type: "tag"; tag: string };
export interface MdImportOptions { mode: "copy" | "link"; layout: "firstLevelNotebooks" | "sourceAsNotebook"; assignIds: boolean }
export interface CustomColors { text: string | null; accent: string | null; background: string | null; button: string | null }
export interface Settings {
  vaultPath: string | null;
  theme: string;
  custom: CustomColors;
  fontFamily: string;
  fontSize: number;
  hotkey: string;
  updateCheck: boolean;
  reopenStickies: boolean;
}
export interface AppInfo { version: string; platform: string; vaultPath: string | null; vaultName: string | null; defaultVaultPath: string; hotkeyError: string | null }
export interface VaultInfo { path: string; name: string; id: string; rebuilt: boolean; pages: number }
