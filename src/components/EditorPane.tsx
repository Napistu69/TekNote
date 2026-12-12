import { useCallback, useEffect, useRef, useState } from "react";
import { EditorContent, useEditor } from "@tiptap/react";
import type { Api } from "../lib/api";
import { buildExtensions, getMarkdown, isRoundTripSafe, setAssetResolver } from "../lib/markdown";
import type { PageFull } from "../lib/types";
import { Icon, relTime, STICKY_HEX } from "./common";
import { STICKY_COLORS } from "../lib/types";

interface Props {
  api: Api;
  pageId: string;
  notebooks: { name: string; sections: string[] }[];
  onChanged: () => void;
  onOpenPage: (id: string) => void;
  onTrashed: () => void;
  onBack?: () => void;
  onNewSubpage: (parentId: string) => void;
}

type SaveState = "saved" | "dirty" | "saving" | "error";

function toBase64(buf: ArrayBuffer): string {
  let s = "";
  const b = new Uint8Array(buf);
  for (let i = 0; i < b.length; i += 0x8000) s += String.fromCharCode(...b.subarray(i, i + 0x8000));
  return btoa(s);
}

export default function EditorPane({ api, pageId, notebooks, onChanged, onOpenPage, onTrashed, onBack, onNewSubpage }: Props) {
  const [page, setPage] = useState<PageFull | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [source, setSource] = useState(false);
  const [lossy, setLossy] = useState(false);
  const [raw, setRaw] = useState("");
  const [title, setTitle] = useState("");
  const [tagText, setTagText] = useState("");
  const [state, setState] = useState<SaveState>("saved");
  const [notice, setNotice] = useState<string | null>(null);
  const [filing, setFiling] = useState(false);
  const hashRef = useRef<string | null>(null);
  const timer = useRef<number | null>(null);
  const pending = useRef<{ body?: string; title?: string; tags?: string[]; pinned?: boolean; color?: string } | null>(null);
  const pageRef = useRef<PageFull | null>(null);
  pageRef.current = page;

  const flush = useCallback(async () => {
    const pg = pageRef.current;
    const ch = pending.current;
    if (!pg || !ch) return;
    pending.current = null;
    setState("saving");
    try {
      const out = await api.savePage({ id: pg.id, body: ch.body ?? pg.body, title: ch.title ?? null, tags: ch.tags ?? null, pinned: ch.pinned ?? null, color: ch.color ?? null, baseHash: hashRef.current });
      hashRef.current = out.page.hash;
      setPage(out.page);
      if (out.conflictCopy) {
        setNotice("This note changed on another device. Your version was kept safely as “" + out.conflictCopy.split("/").pop() + "”. Showing the newer file.");
        loadInto(out.page);
      }
      setState(pending.current ? "dirty" : "saved");
      onChanged();
    } catch (e) {
      setState("error");
      setError(String(e));
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [api, onChanged]);

  const queue = useCallback((ch: NonNullable<typeof pending.current>) => {
    pending.current = { ...(pending.current ?? {}), ...ch };
    setState("dirty");
    if (timer.current) window.clearTimeout(timer.current);
    timer.current = window.setTimeout(() => void flush(), 600);
  }, [flush]);

  const editor = useEditor({
    extensions: buildExtensions("Start writing… Type [[ to link a page, - [ ] for a checklist."),
    content: "",
    editorProps: {
      attributes: { class: "prose", spellcheck: "true" },
      handleClickOn: (_view, _pos, node) => {
        if (node.type.name === "wikiLink") {
          const target = String(node.attrs.target).split("#")[0];
          void api.resolveLink(target).then((id) => (id ? onOpenPage(id) : setNotice("No page called “" + target + "” yet.")));
          return true;
        }
        return false;
      },
      handlePaste: (_view, event) => {
        const files = Array.from(event.clipboardData?.files ?? []).filter((f) => f.type.startsWith("image/"));
        if (!files.length || !pageRef.current) return false;
        void (async () => {
          for (const f of files) {
            const link = await api.saveAttachment(pageRef.current!.id, f.name || "pasted.png", toBase64(await f.arrayBuffer()));
            editorRef.current?.chain().focus().setImage({ src: link, alt: f.name || "image" }).run();
          }
        })();
        return true;
      },
    },
    onUpdate: ({ editor: e }) => {
      if (loading.current) return;
      queue({ body: getMarkdown(e) });
    },
  });
  const editorRef = useRef(editor);
  editorRef.current = editor;
  const loading = useRef(false);

  const loadInto = useCallback((pg: PageFull) => {
    const e = editorRef.current;
    const safe = isRoundTripSafe(pg.body);
    setLossy(!safe);
    setSource(!safe);
    setRaw(pg.body);
    if (e) {
      loading.current = true;
      e.setEditable(!pg.readonly);
      e.commands.setContent(safe ? pg.body : "", { emitUpdate: false });
      loading.current = false;
    }
  }, []);

  useEffect(() => {
    let alive = true;
    setError(null);
    setNotice(null);
    setFiling(false);
    void (async () => {
      if (timer.current) {
        window.clearTimeout(timer.current);
        await flush();
      }
      try {
        const [pg, dir] = await Promise.all([api.readPage(pageId), api.pageDir(pageId)]);
        if (!alive) return;
        setAssetResolver((src) => api.assetUrl(dir, src));
        hashRef.current = pg.hash;
        setPage(pg);
        setTitle(pg.title);
        setTagText(pg.tags.join(", "));
        setState("saved");
        loadInto(pg);
      } catch (e) {
        if (alive) setError(String(e));
      }
    })();
    return () => {
      alive = false;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [pageId, api, editor]);

  // Reload when the file changes on disk and we have no unsaved edits.
  useEffect(
    () =>
      api.onVaultChanged(async () => {
        const pg = pageRef.current;
        if (!pg || pending.current) return;
        try {
          const fresh = await api.readPage(pg.id);
          if (fresh.hash !== hashRef.current) {
            hashRef.current = fresh.hash;
            setPage(fresh);
            setTitle(fresh.title);
            loadInto(fresh);
            setNotice("Updated from disk.");
          }
        } catch {
          /* page moved or deleted */
        }
      }),
    [api, loadInto],
  );

  useEffect(() => () => {
    if (timer.current) {
      window.clearTimeout(timer.current);
      void flush();
    }
  }, [flush]);

  if (error && !page) return <section className="editor glass"><p className="empty">{error}</p></section>;
  if (!page) return <section className="editor glass"><p className="empty">Loading…</p></section>;

  const e = editor;
  const tb = (icon: Parameters<typeof Icon>[0]["name"], label: string, run: () => void, active = false) => (
    <button className={"tb" + (active ? " active" : "")} title={label} aria-label={label} onMouseDown={(ev) => ev.preventDefault()} onClick={run} disabled={page.readonly || source}>
      <Icon name={icon} />
    </button>
  );
  const tbText = (text: string, label: string, run: () => void, active = false) => (
    <button className={"tb tb-text" + (active ? " active" : "")} title={label} aria-label={label} onMouseDown={(ev) => ev.preventDefault()} onClick={run} disabled={page.readonly || source}>
      {text}
    </button>
  );
  const isSticky = page.kind === "sticky";

  return (
    <section className="editor glass" aria-label="Editor">
      <div className="ed-head">
        {onBack && (
          <button className="icon-btn" onClick={onBack} aria-label="Back to list" title="Back">
            <Icon name="back" />
          </button>
        )}
        {isSticky && <span className="dot big" style={{ background: STICKY_HEX[page.color ?? "yellow"] }} aria-hidden="true" />}
        <input
          className="title-input"
          value={title}
          disabled={page.readonly || isSticky}
          aria-label="Page title"
          title={isSticky ? "A sticky's title is its first line" : "Page title (also the file name)"}
          onChange={(ev) => {
            setTitle(ev.target.value);
            if (ev.target.value.trim()) queue({ title: ev.target.value.trim() });
          }}
        />
        <span className={"save-state " + state} role="status">
          {state === "saved" ? "Saved" : state === "saving" ? "Saving…" : state === "dirty" ? "Editing…" : "Not saved"}
        </span>
      </div>
      <div className="ed-meta">
        <span className="crumbs" title={page.path}>
          <Icon name={isSticky ? "sticky" : "book"} />
          <span className="ellipsis">{[page.notebook, page.section].filter(Boolean).join(" › ") || "Loose"}</span>
        </span>
        <span className="muted small">Updated {relTime(page.updated)}</span>
        <label className="tags-edit">
          <Icon name="tag" />
          <input
            value={tagText}
            placeholder="tags, comma separated"
            disabled={page.readonly}
            aria-label="Tags"
            onChange={(ev) => {
              setTagText(ev.target.value);
              queue({ tags: ev.target.value.split(",").map((t) => t.trim().replace(/^#/, "")).filter(Boolean) });
            }}
          />
        </label>
        <div className="ed-actions">
          <button className={"btn ghost small" + (page.pinned ? " on" : "")} disabled={page.readonly} onClick={() => { setPage({ ...page, pinned: !page.pinned }); queue({ pinned: !page.pinned }); }} title="Pin to the Pinned list">
            <Icon name="star" /> {page.pinned ? "Pinned" : "Pin"}
          </button>
          {isSticky ? (
            <>
              <button className="btn ghost small" onClick={() => void api.openSticky(page.id)} title="Float this sticky on the desktop">
                <Icon name="open" /> Float
              </button>
              <button className="btn ghost small" onClick={() => setFiling((f) => !f)} disabled={page.readonly} title="Move into a notebook as a page">
                <Icon name="up" /> File as page
              </button>
            </>
          ) : (
            <>
              <button className="btn ghost small" disabled={page.readonly} onClick={() => onNewSubpage(page.id)} title="Add a subpage under this page">
                <Icon name="plus" /> Subpage
              </button>
              <button className="btn ghost small" disabled={page.readonly} onClick={async () => { await api.demoteToSticky(page.id); onChanged(); }} title="Turn into a floating sticky">
                <Icon name="sticky" /> To sticky
              </button>
            </>
          )}
          <button className="btn ghost small danger" disabled={page.readonly} onClick={async () => { await api.trashPage(page.id); onTrashed(); }} title="Move to Trash (kept 30 days)">
            <Icon name="trash" /> Trash
          </button>
        </div>
      </div>
      {isSticky && (
        <div className="color-row" role="group" aria-label="Sticky colour">
          {STICKY_COLORS.map((c) => (
            <button key={c} className={"swatch" + (page.color === c ? " on" : "")} style={{ background: STICKY_HEX[c] }} title={c} aria-label={c} onClick={() => { setPage({ ...page, color: c }); queue({ color: c }); }} />
          ))}
        </div>
      )}
      {filing && <FileAsPage notebooks={notebooks} onCancel={() => setFiling(false)} onFile={async (nb, sec) => { await api.promoteSticky(page.id, nb, sec); setFiling(false); onChanged(); onOpenPage(page.id); }} />}
      {notice && (
        <div className="notice" role="status">
          <span>{notice}</span>
          <button className="icon-btn tiny ghost" onClick={() => setNotice(null)} aria-label="Dismiss"><Icon name="close" /></button>
        </div>
      )}
      {page.readonly && <div className="notice">This page is in a linked folder. Linked folders are read-only in v0.1.</div>}
      {lossy && <div className="notice warn">This page has Markdown the rich editor can’t show exactly, so it opens as source text. Nothing is lost.</div>}
      <div className="toolbar" role="toolbar" aria-label="Formatting">
        {tbText("H1", "Heading 1", () => e?.chain().focus().toggleHeading({ level: 1 }).run(), e?.isActive("heading", { level: 1 }))}
        {tbText("H2", "Heading 2", () => e?.chain().focus().toggleHeading({ level: 2 }).run(), e?.isActive("heading", { level: 2 }))}
        {tbText("H3", "Heading 3", () => e?.chain().focus().toggleHeading({ level: 3 }).run(), e?.isActive("heading", { level: 3 }))}
        <span className="tb-sep" />
        {tbText("B", "Bold", () => e?.chain().focus().toggleBold().run(), e?.isActive("bold"))}
        {tbText("I", "Italic", () => e?.chain().focus().toggleItalic().run(), e?.isActive("italic"))}
        {tbText("S", "Strikethrough", () => e?.chain().focus().toggleStrike().run(), e?.isActive("strike"))}
        {tb("code", "Inline code", () => e?.chain().focus().toggleCode().run(), e?.isActive("code"))}
        <span className="tb-sep" />
        {tb("list", "Bullet list", () => e?.chain().focus().toggleBulletList().run(), e?.isActive("bulletList"))}
        {tb("olist", "Numbered list", () => e?.chain().focus().toggleOrderedList().run(), e?.isActive("orderedList"))}
        {tb("check", "Checklist", () => e?.chain().focus().toggleTaskList().run(), e?.isActive("taskList"))}
        {tb("quote", "Quote", () => e?.chain().focus().toggleBlockquote().run(), e?.isActive("blockquote"))}
        {tb("source", "Code block", () => e?.chain().focus().toggleCodeBlock().run(), e?.isActive("codeBlock"))}
        {tb("table", "Insert table", () => e?.chain().focus().insertTable({ rows: 3, cols: 3, withHeaderRow: true }).run())}
        {tb("hr", "Divider", () => e?.chain().focus().setHorizontalRule().run())}
        <span className="tb-sep" />
        {tb("link", "Link to a page ([[Page]])", () => e?.chain().focus().insertContent({ type: "wikiLink", attrs: { target: "Page title" } }).run())}
        {tb("clip", "Attach a file or image", async () => {
          const path = await api.pickFile("Attach a file");
          if (!path) return;
          const link = await api.attachPath(page.id, path);
          const name = path.split(/[\\/]/).pop() ?? "file";
          if (/\.(png|jpe?g|gif|webp|svg|bmp)$/i.test(name)) e?.chain().focus().setImage({ src: link, alt: name }).run();
          else e?.chain().focus().insertContent({ type: "text", text: name, marks: [{ type: "link", attrs: { href: link } }] }).run();
        })}
        <span className="tb-grow" />
        <button className={"tb tb-text" + (source ? " active" : "")} title="Show the Markdown source" aria-label="Markdown source" onClick={() => {
          if (!source) setRaw(e ? getMarkdown(e) : page.body);
          else if (e && isRoundTripSafe(raw)) { loading.current = true; e.commands.setContent(raw, { emitUpdate: false }); loading.current = false; setLossy(false); }
          else if (!isRoundTripSafe(raw)) { setLossy(true); return; }
          setSource(!source);
        }}>
          {"</>"}
        </button>
      </div>
      <div className="ed-body">
        {source ? (
          <textarea className="source" value={raw} spellCheck={false} disabled={page.readonly} aria-label="Markdown source" onChange={(ev) => { setRaw(ev.target.value); queue({ body: ev.target.value }); }} />
        ) : (
          <EditorContent editor={editor} className="ed-content" />
        )}
      </div>
    </section>
  );
}

function FileAsPage({ notebooks, onFile, onCancel }: { notebooks: { name: string; sections: string[] }[]; onFile: (nb: string, sec: string | null) => void; onCancel: () => void }) {
  const [nb, setNb] = useState(notebooks[0]?.name ?? "");
  const [sec, setSec] = useState("");
  const sections = notebooks.find((n) => n.name === nb)?.sections ?? [];
  return (
    <form className="file-as" onSubmit={(ev) => { ev.preventDefault(); if (nb.trim()) onFile(nb.trim(), sec.trim() || null); }}>
      <label>Notebook
        <input list="nb-list" value={nb} onChange={(ev) => setNb(ev.target.value)} placeholder="Notebook" />
        <datalist id="nb-list">{notebooks.map((n) => <option key={n.name} value={n.name} />)}</datalist>
      </label>
      <label>Section
        <input list="sec-list" value={sec} onChange={(ev) => setSec(ev.target.value)} placeholder="(optional)" />
        <datalist id="sec-list">{sections.map((s) => <option key={s} value={s} />)}</datalist>
      </label>
      <button className="btn small" type="submit">File it</button>
      <button className="btn ghost small" type="button" onClick={onCancel}>Cancel</button>
    </form>
  );
}
