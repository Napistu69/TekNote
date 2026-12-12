import { useState } from "react";
import type { PageNode, SavedSearch, TagCount, Tree } from "../lib/types";
import { Icon, InlineInput } from "./common";

export type View =
  | { type: "inbox" } | { type: "pinned" } | { type: "stickies" } | { type: "all" } | { type: "trash" } | { type: "conflicts" }
  | { type: "notebook"; name: string } | { type: "section"; notebook: string; section: string }
  | { type: "tag"; tag: string } | { type: "search"; query: string; savedId?: string };

export function viewKey(v: View): string {
  return JSON.stringify(v);
}

interface Props {
  tree: Tree;
  tags: TagCount[];
  searches: SavedSearch[];
  view: View;
  selectedId: string | null;
  trashCount: number;
  conflictCount: number;
  onView: (v: View) => void;
  onOpenPage: (id: string) => void;
  onNewNotebook: (name: string) => void;
  onNewSection: (notebook: string, name: string) => void;
  onDeleteSearch: (id: string) => void;
}

function PageTree({ nodes, selectedId, onOpen, depth }: { nodes: PageNode[]; selectedId: string | null; onOpen: (id: string) => void; depth: number }) {
  return (
    <ul className="tree-pages">
      {nodes.map((n) => (
        <li key={n.id}>
          <button className={"tree-row page-row" + (n.id === selectedId ? " active" : "")} style={{ paddingInlineStart: `${0.6 + depth * 0.9}rem` }} onClick={() => onOpen(n.id)} title={n.title}>
            <Icon name={n.kind === "sticky" ? "sticky" : "page"} />
            <span className="label">{n.title}</span>
          </button>
          {n.children.length > 0 && <PageTree nodes={n.children} selectedId={selectedId} onOpen={onOpen} depth={depth + 1} />}
        </li>
      ))}
    </ul>
  );
}

export default function Sidebar(p: Props) {
  const [open, setOpen] = useState<Record<string, boolean>>({});
  const [adding, setAdding] = useState<string | null>(null);
  const isOpen = (k: string) => open[k] ?? true;
  const toggle = (k: string) => setOpen((o) => ({ ...o, [k]: !isOpen(k) }));
  const cur = viewKey(p.view);
  const row = (v: View, icon: Parameters<typeof Icon>[0]["name"], label: string, count?: number) => (
    <button className={"nav-row" + (cur === viewKey(v) ? " active" : "")} onClick={() => p.onView(v)}>
      <Icon name={icon} />
      <span className="label">{label}</span>
      {count != null && count > 0 && <span className="count">{count}</span>}
    </button>
  );
  return (
    <nav className="sidebar glass" aria-label="Library">
      <div className="nav-group">
        {row({ type: "inbox" }, "inbox", "Inbox", p.tree.inbox.length)}
        {row({ type: "pinned" }, "star", "Pinned")}
        {row({ type: "stickies" }, "sticky", "Stickies")}
        {row({ type: "all" }, "page", "All pages")}
        {row({ type: "trash" }, "trash", "Trash", p.trashCount)}
        {p.conflictCount > 0 && row({ type: "conflicts" }, "warn", "Conflicts", p.conflictCount)}
      </div>

      <div className="nav-head">
        <span>Saved searches</span>
      </div>
      <div className="nav-group">
        {p.searches.length === 0 && <p className="hint">Search, then press “Save search”.</p>}
        {p.searches.map((s) => (
          <div key={s.id} className="nav-row-wrap">
            {row({ type: "search", query: s.query, savedId: s.id }, "search", s.name)}
            <button className="icon-btn tiny ghost" title={`Delete “${s.name}”`} aria-label={`Delete saved search ${s.name}`} onClick={() => p.onDeleteSearch(s.id)}>
              <Icon name="close" />
            </button>
          </div>
        ))}
      </div>

      <div className="nav-head">
        <span>Notebooks</span>
        <button className="icon-btn tiny" title="New notebook" aria-label="New notebook" onClick={() => setAdding("::nb")}>
          <Icon name="plus" />
        </button>
      </div>
      {adding === "::nb" && <InlineInput placeholder="Notebook name" onCancel={() => setAdding(null)} onSubmit={(v) => { p.onNewNotebook(v); setAdding(null); }} />}
      <div className="nav-group tree">
        {p.tree.notebooks.length === 0 && <p className="hint">No notebooks yet.</p>}
        {p.tree.notebooks.map((nb) => {
          const k = "nb:" + nb.name;
          return (
            <div key={nb.name} className="tree-nb">
              <div className="tree-line">
                <button className="icon-btn tiny ghost twisty" aria-label={isOpen(k) ? "Collapse" : "Expand"} onClick={() => toggle(k)} data-open={isOpen(k) ? "1" : "0"}>
                  <Icon name="chevron" />
                </button>
                <button className={"tree-row nb-row" + (cur === viewKey({ type: "notebook", name: nb.name }) ? " active" : "")} onClick={() => p.onView({ type: "notebook", name: nb.name })} title={nb.name}>
                  <Icon name="book" />
                  <span className="label">{nb.name}{nb.linked ? " (linked)" : ""}</span>
                </button>
                {!nb.linked && (
                  <button className="icon-btn tiny ghost" title={`New section in ${nb.name}`} aria-label={`New section in ${nb.name}`} onClick={() => setAdding(nb.name)}>
                    <Icon name="plus" />
                  </button>
                )}
              </div>
              {adding === nb.name && <InlineInput placeholder="Section name" onCancel={() => setAdding(null)} onSubmit={(v) => { p.onNewSection(nb.name, v); setAdding(null); }} />}
              {isOpen(k) && (
                <div className="tree-children">
                  <PageTree nodes={nb.pages} selectedId={p.selectedId} onOpen={p.onOpenPage} depth={1} />
                  {nb.sections.map((s) => {
                    const sk = k + "/" + s.name;
                    return (
                      <div key={s.name}>
                        <div className="tree-line">
                          <button className="icon-btn tiny ghost twisty" aria-label={isOpen(sk) ? "Collapse" : "Expand"} onClick={() => toggle(sk)} data-open={isOpen(sk) ? "1" : "0"}>
                            <Icon name="chevron" />
                          </button>
                          <button className={"tree-row sec-row" + (cur === viewKey({ type: "section", notebook: nb.name, section: s.name }) ? " active" : "")} onClick={() => p.onView({ type: "section", notebook: nb.name, section: s.name })} title={s.name}>
                            <Icon name="folder" />
                            <span className="label">{s.name}</span>
                          </button>
                        </div>
                        {isOpen(sk) && <PageTree nodes={s.pages} selectedId={p.selectedId} onOpen={p.onOpenPage} depth={2} />}
                      </div>
                    );
                  })}
                </div>
              )}
            </div>
          );
        })}
      </div>

      <div className="nav-head">
        <span>Tags</span>
      </div>
      <div className="tag-cloud">
        {p.tags.length === 0 && <p className="hint">Add #tags in any note.</p>}
        {p.tags.slice(0, 40).map((t) => (
          <button key={t.tag} className={"chip" + (cur === viewKey({ type: "tag", tag: t.tag }) ? " active" : "")} onClick={() => p.onView({ type: "tag", tag: t.tag })} title={`${t.count} notes`}>
            #{t.tag}
          </button>
        ))}
      </div>
    </nav>
  );
}
