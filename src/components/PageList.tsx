import type { PageSummary, TrashEntry, ConflictInfo } from "../lib/types";
import { Icon, relTime, STICKY_HEX } from "./common";

interface Props {
  title: string;
  subtitle?: string;
  pages: PageSummary[];
  selectedId: string | null;
  onOpen: (id: string) => void;
  onNewPage?: () => void;
  onSaveSearch?: () => void;
  trash?: TrashEntry[];
  onRestore?: (id: string) => void;
  onEmptyTrash?: () => void;
  conflicts?: ConflictInfo[];
  showBack?: boolean;
}

function daysLeft(iso: string): number {
  const t = Date.parse(iso);
  return Math.max(0, 30 - Math.floor((Date.now() - t) / 86400000));
}

export default function PageList(p: Props) {
  return (
    <section className="pagelist glass" aria-label={p.title}>
      <div className="list-head">
        <div className="list-title">
          <h2 title={p.title}>{p.title}</h2>
          {p.subtitle && <span className="muted small">{p.subtitle}</span>}
        </div>
        <div className="list-actions">
          {p.onSaveSearch && (
            <button className="btn ghost small" onClick={p.onSaveSearch}>
              <Icon name="star" /> Save search
            </button>
          )}
          {p.onNewPage && (
            <button className="btn small" onClick={p.onNewPage}>
              <Icon name="plus" /> New page
            </button>
          )}
          {p.onEmptyTrash && (p.trash?.length ?? 0) > 0 && (
            <button className="btn ghost small danger" onClick={p.onEmptyTrash}>
              <Icon name="trash" /> Empty trash
            </button>
          )}
        </div>
      </div>
      <div className="list-scroll">
        {p.trash && (
          <>
            <p className="hint pad">Deleted notes stay here for 30 days, then they are removed for good.</p>
            {p.trash.length === 0 && <p className="empty">Trash is empty.</p>}
            {p.trash.map((t) => (
              <div key={t.trashId} className="row trash-row">
                <div className="row-main">
                  <div className="row-title">{t.title || t.originalPath}</div>
                  <div className="row-meta">{t.originalPath} · {daysLeft(t.deletedAt)} days left</div>
                </div>
                <button className="btn ghost small" onClick={() => p.onRestore?.(t.trashId)}>Restore</button>
              </div>
            ))}
          </>
        )}
        {p.conflicts && (
          <>
            <p className="hint pad">These are copies made by a sync tool (or by TekNote when a file changed on another device). Nothing was deleted; compare and keep what you want.</p>
            {p.conflicts.map((c) => (
              <div key={c.path} className="row">
                <div className="row-main">
                  <div className="row-title">{c.path.split("/").pop()}</div>
                  <div className="row-meta">{c.pattern} · original: {c.original ?? "unknown"}</div>
                </div>
              </div>
            ))}
          </>
        )}
        {!p.trash && !p.conflicts && p.pages.length === 0 && <p className="empty">Nothing here yet.</p>}
        {!p.trash && !p.conflicts &&
          p.pages.map((pg) => (
            <button key={pg.id} className={"row" + (pg.id === p.selectedId ? " active" : "")} onClick={() => p.onOpen(pg.id)}>
              {pg.kind === "sticky" ? <span className="dot" style={{ background: STICKY_HEX[pg.color ?? "yellow"] }} aria-hidden="true" /> : <span className="dot page-dot" aria-hidden="true" />}
              <span className="row-main">
                <span className="row-title">
                  {pg.pinned && <Icon name="star" />}
                  <span className="ellipsis">{pg.title}</span>
                </span>
                <span className="row-preview">{pg.snippet ?? pg.preview}</span>
                <span className="row-meta">
                  {[pg.notebook, pg.section].filter(Boolean).join(" › ") || "Loose"} · {relTime(pg.updated)}
                  {pg.readonly ? " · read-only" : ""}
                </span>
                {pg.tags.length > 0 && (
                  <span className="row-tags">
                    {pg.tags.slice(0, 4).map((t) => (
                      <span key={t} className="chip mini">#{t}</span>
                    ))}
                  </span>
                )}
              </span>
            </button>
          ))}
      </div>
    </section>
  );
}
