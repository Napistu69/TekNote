//! The search index: a rebuildable SQLite cache with FTS5. Never the source of truth.
use crate::model::{ConflictInfo, Kind, PageSummary, TagCount};
use crate::query::{self, Query};
use rusqlite::{params, Connection, OptionalExtension};
use std::path::Path;

pub const SCHEMA_VERSION: &str = "1";

pub struct Index {
    pub conn: Connection,
}

#[derive(Debug, Clone)]
pub struct IndexedPage {
    pub summary: PageSummary,
    pub mtime: i64,
    pub size: i64,
    pub hash: String,
    pub body: String,
    pub links: Vec<(String, bool)>,
    pub has_attachment: bool,
    pub source: Option<String>,
    pub import_key: Option<String>,
}

const SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS meta(key TEXT PRIMARY KEY, value TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS pages(
  id TEXT PRIMARY KEY, path TEXT NOT NULL UNIQUE, title TEXT NOT NULL, kind TEXT NOT NULL,
  notebook TEXT, section TEXT, parent_path TEXT, created TEXT NOT NULL, updated TEXT NOT NULL,
  mtime INTEGER NOT NULL, size INTEGER NOT NULL, hash TEXT NOT NULL, color TEXT, pinned INTEGER NOT NULL,
  readonly INTEGER NOT NULL, has_attachment INTEGER NOT NULL, source TEXT, import_key TEXT, preview TEXT NOT NULL);
CREATE INDEX IF NOT EXISTS pages_import_key ON pages(import_key);
CREATE TABLE IF NOT EXISTS tags(page_id TEXT NOT NULL, tag TEXT NOT NULL);
CREATE INDEX IF NOT EXISTS tags_page ON tags(page_id);
CREATE INDEX IF NOT EXISTS tags_tag ON tags(tag COLLATE NOCASE);
CREATE TABLE IF NOT EXISTS links(page_id TEXT NOT NULL, target TEXT NOT NULL, embed INTEGER NOT NULL);
CREATE INDEX IF NOT EXISTS links_page ON links(page_id);
CREATE TABLE IF NOT EXISTS conflicts(path TEXT PRIMARY KEY, original TEXT, pattern TEXT NOT NULL);
CREATE VIRTUAL TABLE IF NOT EXISTS fts USING fts5(id UNINDEXED, title, body, tags, tokenize = 'unicode61 remove_diacritics 2');
"#;

const COLS: &str = "p.id, p.path, p.title, p.kind, p.notebook, p.section, p.parent_path, p.created, p.updated, p.color, p.pinned, p.readonly, p.preview";

impl Index {
    /// Open (or create) the cache. Returns (index, rebuilt_needed).
    pub fn open(path: &Path) -> rusqlite::Result<(Index, bool)> {
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let existed = path.exists();
        let conn = Connection::open(path)?;
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "synchronous", "NORMAL")?;
        let mut idx = Index { conn };
        let version: Option<String> = if existed {
            idx.conn
                .query_row("SELECT value FROM meta WHERE key='schema_version'", [], |r| r.get(0))
                .optional()
                .unwrap_or(None)
        } else {
            None
        };
        let needs = version.as_deref() != Some(SCHEMA_VERSION);
        if needs {
            idx.reset()?;
        }
        Ok((idx, needs))
    }

    pub fn open_in_memory() -> rusqlite::Result<Index> {
        let conn = Connection::open_in_memory()?;
        let mut idx = Index { conn };
        idx.reset()?;
        Ok(idx)
    }

    /// Drop everything and recreate the empty schema.
    pub fn reset(&mut self) -> rusqlite::Result<()> {
        self.conn.execute_batch(
            "DROP TABLE IF EXISTS meta; DROP TABLE IF EXISTS pages; DROP TABLE IF EXISTS tags;
             DROP TABLE IF EXISTS links; DROP TABLE IF EXISTS conflicts; DROP TABLE IF EXISTS fts;",
        )?;
        self.conn.execute_batch(SCHEMA)?;
        self.conn.execute("INSERT OR REPLACE INTO meta(key, value) VALUES('schema_version', ?1)", [SCHEMA_VERSION])?;
        Ok(())
    }

    pub fn fts5_available(&self) -> bool {
        self.conn
            .query_row("SELECT count(*) FROM fts WHERE fts MATCH 'probe'", [], |r| r.get::<_, i64>(0))
            .is_ok()
    }

    pub fn file_state(&self, path: &str) -> Option<(String, i64, i64, String)> {
        self.conn
            .query_row("SELECT id, mtime, size, hash FROM pages WHERE path=?1", [path], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
            })
            .optional()
            .ok()
            .flatten()
    }

    pub fn path_of(&self, id: &str) -> Option<String> {
        self.conn
            .query_row("SELECT path FROM pages WHERE id=?1", [id], |r| r.get(0))
            .optional()
            .ok()
            .flatten()
    }

    pub fn id_by_import_key(&self, key: &str) -> Option<String> {
        self.conn
            .query_row("SELECT id FROM pages WHERE import_key=?1", [key], |r| r.get(0))
            .optional()
            .ok()
            .flatten()
    }

    pub fn all_paths(&self) -> Vec<String> {
        let mut st = self.conn.prepare("SELECT path FROM pages").unwrap();
        st.query_map([], |r| r.get(0)).unwrap().filter_map(Result::ok).collect()
    }

    pub fn remove_path(&self, path: &str) -> rusqlite::Result<()> {
        if let Some((id, ..)) = self.file_state(path) {
            self.remove_id(&id)?;
        }
        Ok(())
    }

    fn remove_id(&self, id: &str) -> rusqlite::Result<()> {
        self.conn.execute("DELETE FROM pages WHERE id=?1", [id])?;
        self.conn.execute("DELETE FROM tags WHERE page_id=?1", [id])?;
        self.conn.execute("DELETE FROM links WHERE page_id=?1", [id])?;
        self.conn.execute("DELETE FROM fts WHERE id=?1", [id])?;
        Ok(())
    }

    pub fn upsert(&self, p: &IndexedPage) -> rusqlite::Result<()> {
        let s = &p.summary;
        self.remove_path(&s.path)?;
        self.remove_id(&s.id)?;
        self.conn.execute(
            "INSERT INTO pages(id, path, title, kind, notebook, section, parent_path, created, updated, mtime, size, hash,
               color, pinned, readonly, has_attachment, source, import_key, preview)
             VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17,?18,?19)",
            params![
                s.id, s.path, s.title, s.kind.as_str(), s.notebook, s.section, s.parent_path, s.created, s.updated,
                p.mtime, p.size, p.hash, s.color, s.pinned as i64, s.readonly as i64, p.has_attachment as i64,
                p.source, p.import_key, s.preview
            ],
        )?;
        for t in &s.tags {
            self.conn.execute("INSERT INTO tags(page_id, tag) VALUES(?1, ?2)", params![s.id, t])?;
        }
        for (target, embed) in &p.links {
            self.conn.execute("INSERT INTO links(page_id, target, embed) VALUES(?1,?2,?3)", params![s.id, target, *embed as i64])?;
        }
        self.conn.execute(
            "INSERT INTO fts(id, title, body, tags) VALUES(?1,?2,?3,?4)",
            params![s.id, s.title, p.body, s.tags.join(" ")],
        )?;
        Ok(())
    }

    pub fn set_conflicts(&self, list: &[ConflictInfo]) -> rusqlite::Result<()> {
        self.conn.execute("DELETE FROM conflicts", [])?;
        for c in list {
            self.conn.execute(
                "INSERT OR REPLACE INTO conflicts(path, original, pattern) VALUES(?1,?2,?3)",
                params![c.path, c.original, c.pattern],
            )?;
        }
        Ok(())
    }

    pub fn conflicts(&self) -> Vec<ConflictInfo> {
        let mut st = self.conn.prepare("SELECT path, original, pattern FROM conflicts ORDER BY path").unwrap();
        st.query_map([], |r| Ok(ConflictInfo { path: r.get(0)?, original: r.get(1)?, pattern: r.get(2)? }))
            .unwrap()
            .filter_map(Result::ok)
            .collect()
    }

    fn tags_of(&self, id: &str) -> Vec<String> {
        let mut st = self.conn.prepare_cached("SELECT tag FROM tags WHERE page_id=?1").unwrap();
        st.query_map([id], |r| r.get(0)).unwrap().filter_map(Result::ok).collect()
    }

    fn row_to_summary(&self, r: &rusqlite::Row) -> rusqlite::Result<PageSummary> {
        let id: String = r.get(0)?;
        let kind: String = r.get(3)?;
        Ok(PageSummary {
            tags: Vec::new(),
            id,
            path: r.get(1)?,
            title: r.get(2)?,
            kind: Kind::parse(&kind),
            notebook: r.get(4)?,
            section: r.get(5)?,
            parent_path: r.get(6)?,
            created: r.get(7)?,
            updated: r.get(8)?,
            color: r.get(9)?,
            pinned: r.get::<_, i64>(10)? != 0,
            readonly: r.get::<_, i64>(11)? != 0,
            preview: r.get(12)?,
            snippet: None,
        })
    }

    fn fill_tags(&self, mut v: Vec<PageSummary>) -> Vec<PageSummary> {
        for s in v.iter_mut() {
            s.tags = self.tags_of(&s.id);
        }
        v
    }

    pub fn get(&self, id: &str) -> Option<PageSummary> {
        let sql = format!("SELECT {COLS} FROM pages p WHERE p.id=?1");
        let s = self.conn.query_row(&sql, [id], |r| self.row_to_summary(r)).optional().ok().flatten()?;
        Some(self.fill_tags(vec![s]).remove(0))
    }

    pub fn list_where(&self, clause: &str, args: &[&dyn rusqlite::ToSql], order: &str) -> Vec<PageSummary> {
        let sql = format!("SELECT {COLS} FROM pages p WHERE {clause} ORDER BY {order}");
        let mut st = self.conn.prepare(&sql).unwrap();
        let rows: Vec<PageSummary> =
            st.query_map(args, |r| self.row_to_summary(r)).unwrap().filter_map(Result::ok).collect();
        self.fill_tags(rows)
    }

    pub fn count(&self) -> i64 {
        self.conn.query_row("SELECT count(*) FROM pages", [], |r| r.get(0)).unwrap_or(0)
    }

    pub fn tag_counts(&self) -> Vec<TagCount> {
        let mut st = self
            .conn
            .prepare("SELECT tag, count(DISTINCT page_id) FROM tags GROUP BY lower(tag) ORDER BY lower(tag)")
            .unwrap();
        st.query_map([], |r| Ok(TagCount { tag: r.get(0)?, count: r.get(1)? }))
            .unwrap()
            .filter_map(Result::ok)
            .collect()
    }

    /// Run a parsed v1 query. Text parts go through FTS5, filters through SQL.
    pub fn search(&self, q: &Query, limit: usize) -> rusqlite::Result<Vec<PageSummary>> {
        let mut args: Vec<Box<dyn rusqlite::ToSql>> = Vec::new();
        let pos = query::fts_positive(q);
        let (mut sql, order) = if let Some(m) = &pos {
            args.push(Box::new(m.clone()));
            (
                format!("SELECT {COLS}, snippet(fts, 2, '[', ']', '…', 12) FROM fts JOIN pages p ON p.id = fts.id WHERE fts MATCH ?1"),
                "bm25(fts, 0.0, 10.0, 1.0, 5.0), p.updated DESC".to_string(),
            )
        } else {
            (format!("SELECT {COLS}, NULL FROM pages p WHERE 1=1"), "p.pinned DESC, p.updated DESC".to_string())
        };
        if let Some(neg) = query::fts_negative(q) {
            args.push(Box::new(neg));
            sql.push_str(&format!(" AND p.id NOT IN (SELECT id FROM fts WHERE fts MATCH ?{})", args.len()));
        }
        for f in &q.filters {
            let not = if f.negate { "NOT " } else { "" };
            let push = |v: String, args: &mut Vec<Box<dyn rusqlite::ToSql>>| {
                args.push(Box::new(v));
                args.len()
            };
            let cond = match f.key.as_str() {
                "tag" => {
                    let n = push(f.value.trim_start_matches('#').to_string(), &mut args);
                    format!("EXISTS(SELECT 1 FROM tags t WHERE t.page_id = p.id AND (t.tag = ?{n} COLLATE NOCASE OR lower(t.tag) LIKE lower(?{n}) || '/%'))")
                }
                "notebook" => {
                    let n = push(f.value.clone(), &mut args);
                    format!("p.notebook = ?{n} COLLATE NOCASE")
                }
                "section" => {
                    let n = push(f.value.clone(), &mut args);
                    format!("p.section = ?{n} COLLATE NOCASE")
                }
                "kind" => {
                    let n = push(f.value.clone(), &mut args);
                    format!("p.kind = ?{n}")
                }
                "pinned" => "p.pinned = 1".to_string(),
                "has" => match f.value.as_str() {
                    "attachment" | "attachments" | "file" => "p.has_attachment = 1".to_string(),
                    "tag" | "tags" => "EXISTS(SELECT 1 FROM tags t WHERE t.page_id = p.id)".to_string(),
                    "link" | "links" => "EXISTS(SELECT 1 FROM links l WHERE l.page_id = p.id)".to_string(),
                    _ => "0".to_string(),
                },
                "source" => {
                    let n = push(format!("%{}%", f.value), &mut args);
                    format!("p.source LIKE ?{n}")
                }
                "created" | "updated" => {
                    let op = match f.op.as_str() {
                        ">" | "<" | ">=" | "<=" | "=" => f.op.as_str(),
                        _ => "=",
                    };
                    let n = push(f.value.clone(), &mut args);
                    let len = f.value.len().min(25);
                    format!("substr(p.{}, 1, {len}) {op} ?{n}", f.key)
                }
                "is" => "0".to_string(),
                _ => "1".to_string(),
            };
            sql.push_str(&format!(" AND {not}({cond})"));
        }
        sql.push_str(&format!(" ORDER BY {order} LIMIT {limit}"));
        let mut st = self.conn.prepare(&sql)?;
        let refs: Vec<&dyn rusqlite::ToSql> = args.iter().map(|b| b.as_ref()).collect();
        let rows = st
            .query_map(refs.as_slice(), |r| {
                let mut s = self.row_to_summary(r)?;
                s.snippet = r.get(13)?;
                Ok(s)
            })?
            .filter_map(Result::ok)
            .collect();
        Ok(self.fill_tags(rows))
    }
}
