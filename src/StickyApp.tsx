import { useCallback, useEffect, useRef, useState } from "react";
import { Icon, STICKY_HEX } from "./components/common";
import { getApi, type Api } from "./lib/api";
import { applyTheme, normalizeSettings } from "./lib/theme";
import { STICKY_COLORS, type PageFull, type StickyWindow } from "./lib/types";

/** A Quick Sticky: one small borderless always-on-top window per note. */
export default function StickyApp({ id }: { id: string }) {
  const [api, setApi] = useState<Api | null>(null);
  const [page, setPage] = useState<PageFull | null>(null);
  const [text, setText] = useState("");
  const [win, setWin] = useState<StickyWindow | null>(null);
  const [palette, setPalette] = useState(false);
  const [filing, setFiling] = useState(false);
  const [nb, setNb] = useState("");
  const [sec, setSec] = useState("");
  const [status, setStatus] = useState("");
  const hash = useRef<string | null>(null);
  const timer = useRef<number | null>(null);
  const textRef = useRef("");
  const barRef = useRef<HTMLDivElement | null>(null);
  // Collapsed = only the title bar shows; it can wrap to two rows with very large text.
  const barHeight = () => Math.ceil(barRef.current?.getBoundingClientRect().height ?? 44);

  useEffect(() => { void getApi().then(setApi); }, []);
  useEffect(() => {
    if (!api) return;
    void (async () => {
      applyTheme(normalizeSettings(await api.getSettings()));
      const p = await api.readPage(id);
      hash.current = p.hash;
      setPage(p); setText(p.body); textRef.current = p.body;
      const w = (await api.stickyWindows()).find((x) => x.id === id) ?? { id, x: null, y: null, width: 280, height: 260, open: true, onTop: true, collapsed: false, opacity: 1 };
      setWin(w);
    })();
  }, [api, id]);

  const save = useCallback(async (patch: { color?: string } = {}) => {
    if (!api || !page) return;
    const out = await api.savePage({ id, body: textRef.current, color: patch.color ?? null, baseHash: hash.current });
    hash.current = out.page.hash;
    setPage(out.page);
    setStatus(out.conflictCopy ? "Changed elsewhere; your text was kept as a copy." : "");
  }, [api, page, id]);

  const onType = (v: string) => {
    setText(v); textRef.current = v;
    if (timer.current) window.clearTimeout(timer.current);
    timer.current = window.setTimeout(() => void save(), 500);
  };

  const updateWin = async (patch: Partial<StickyWindow>) => {
    if (!api || !win) return;
    const next = { ...win, ...patch };
    setWin(next);
    await api.setStickyWindow(next);
    if (api.isDesktop && "collapsed" in patch) {
      const { getCurrentWindow } = await import("@tauri-apps/api/window");
      const { LogicalSize } = await import("@tauri-apps/api/dpi");
      await getCurrentWindow().setSize(new LogicalSize(next.width, next.collapsed ? barHeight() : next.height));
    }
  };

  // Remember where the sticky sits (machine-local, never in the vault).
  useEffect(() => {
    if (!api?.isDesktop || !win) return;
    let un: (() => void)[] = [];
    let t: number | null = null;
    void (async () => {
      const { getCurrentWindow } = await import("@tauri-apps/api/window");
      const w = getCurrentWindow();
      const persist = () => {
        if (t) window.clearTimeout(t);
        t = window.setTimeout(async () => {
          const f = await w.scaleFactor();
          const pos = (await w.outerPosition()).toLogical(f);
          const size = (await w.innerSize()).toLogical(f);
          setWin((cur) => {
            if (!cur) return cur;
            const next = { ...cur, x: pos.x, y: pos.y, width: size.width, height: cur.collapsed ? cur.height : size.height };
            void api.setStickyWindow(next);
            return next;
          });
        }, 400);
      };
      un = [await w.onMoved(persist), await w.onResized(persist)];
    })();
    return () => un.forEach((u) => u());
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [api, win?.id]);

  if (!page || !win) return <div className="sticky-loading" />;
  const color = page.color ?? "yellow";
  const dark = color === "charcoal";
  const body = (
    <div className={"sticky" + (dark ? " dark" : "") + (win.collapsed ? " collapsed" : "")} style={{ background: STICKY_HEX[color] }}>
      <div className="sticky-bar" data-tauri-drag-region ref={barRef}>
        <button className="s-btn" title="Colour" aria-label="Colour" onClick={() => setPalette((p) => !p)}><span className="s-dot" style={{ background: STICKY_HEX[color] }} /></button>
        <span className="s-title" data-tauri-drag-region>{page.title}</span>
        <button className={"s-btn" + (win.onTop ? " on" : "")} title={win.onTop ? "Unpin (stop staying on top)" : "Pin on top"} aria-label="Pin on top" onClick={() => void updateWin({ onTop: !win.onTop })}><Icon name="pin" /></button>
        <button className="s-btn" title={win.collapsed ? "Expand" : "Collapse"} aria-label={win.collapsed ? "Expand" : "Collapse"} onClick={() => void updateWin({ collapsed: !win.collapsed })}><Icon name={win.collapsed ? "expand" : "collapse"} /></button>
        <button className="s-btn" title="File into a notebook as a page" aria-label="Promote to page" onClick={() => setFiling((f) => !f)}><Icon name="up" /></button>
        <button className="s-btn" title="Open in TekNote" aria-label="Open in TekNote" onClick={() => void api!.showMain(id)}><Icon name="open" /></button>
        <button className="s-btn" title="Move to Trash" aria-label="Trash" onClick={async () => { await api!.trashPage(id); if (api!.isDesktop) { const { getCurrentWindow } = await import("@tauri-apps/api/window"); await getCurrentWindow().close(); } }}><Icon name="trash" /></button>
        <button className="s-btn" title="Hide (the note stays saved)" aria-label="Hide" onClick={() => void updateWin({ open: false })}><Icon name="close" /></button>
      </div>
      {!win.collapsed && (
        <>
          {palette && (
            <div className="s-palette" role="group" aria-label="Sticky colour">
              {STICKY_COLORS.map((c) => (
                <button key={c} className={"swatch" + (c === color ? " on" : "")} style={{ background: STICKY_HEX[c] }} title={c} aria-label={c} onClick={() => { setPalette(false); void save({ color: c }); }} />
              ))}
            </div>
          )}
          {filing && (
            <form className="s-file" onSubmit={async (e) => { e.preventDefault(); if (!nb.trim()) return; await api!.promoteSticky(id, nb.trim(), sec.trim() || null); setStatus("Filed into " + nb + "."); setFiling(false); }}>
              <input value={nb} onChange={(e) => setNb(e.target.value)} placeholder="Notebook" aria-label="Notebook" />
              <input value={sec} onChange={(e) => setSec(e.target.value)} placeholder="Section (optional)" aria-label="Section" />
              <button type="submit">File</button>
            </form>
          )}
          <textarea className="s-text" value={text} autoFocus placeholder="Type a quick note…" aria-label="Sticky text" onChange={(e) => onType(e.target.value)} onBlur={() => void save()} />
          {status && <div className="s-status">{status}</div>}
        </>
      )}
    </div>
  );
  if (api?.isDesktop) return body;
  // Browser demo: show the sticky as it floats over the desktop.
  return (
    <div className="sticky-demo">
      <div className="sticky-demo-frame" style={{ width: win.width, height: win.collapsed ? barHeight() : win.height }}>{body}</div>
    </div>
  );
}
