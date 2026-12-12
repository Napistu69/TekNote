//! Windows Sticky Notes (classic) importer: plum.sqlite.
//! Read-only: we copy plum.sqlite (+ -wal, -shm) to a temp folder, open the copy, read, delete it.
use crate::frontmatter;
use crate::import_md::write_report;
use crate::model::{ImportReport, StickyWindow};
use crate::util::{self, atomic_write, rel_string, sanitize_file_name, unique_path};
use crate::vault::{Error, Result, Vault};
use regex::Regex;
use rusqlite::{types::ValueRef, Connection, OpenFlags};
use serde::{Deserialize, Serialize};
use serde_yaml::{Mapping, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

static ID_PREFIX: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\\id=[0-9A-Fa-f]{8}-[0-9A-Fa-f]{4}-[0-9A-Fa-f]{4}-[0-9A-Fa-f]{4}-[0-9A-Fa-f]{12} ?").unwrap());

/// .NET ticks (100 ns since 0001-01-01 UTC) to Unix epoch offset in seconds.
pub const TICKS_EPOCH_OFFSET_SECS: i64 = 62_135_596_800;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct PlumOptions {
    pub include_deleted: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PlumNote {
    pub id: String,
    pub text: String,
    pub theme: Option<String>,
    pub created: Option<String>,
    pub updated: Option<String>,
    pub deleted: bool,
}

/// %LocalAppData%\Packages\Microsoft.MicrosoftStickyNotes_8wekyb3d8bbwe\LocalState
pub fn default_local_state() -> Option<PathBuf> {
    let base = std::env::var_os("LOCALAPPDATA")?;
    Some(PathBuf::from(base).join("Packages").join("Microsoft.MicrosoftStickyNotes_8wekyb3d8bbwe").join("LocalState"))
}

pub fn ticks_to_iso(ticks: i64) -> Option<String> {
    if ticks <= 0 {
        return None;
    }
    let secs = ticks.div_euclid(10_000_000) - TICKS_EPOCH_OFFSET_SECS;
    let nanos = (ticks.rem_euclid(10_000_000) * 100) as u32;
    let dt = chrono::DateTime::<chrono::Utc>::from_timestamp(secs, nanos)?;
    Some(dt.with_timezone(&chrono::Local).to_rfc3339_opts(chrono::SecondsFormat::Secs, false))
}

/// Remove the "\id=<guid> " prefix (41 chars) from every line.
pub fn strip_id_prefix(text: &str) -> String {
    text.split('\n')
        .map(|l| {
            let l = l.trim_end_matches('\r');
            ID_PREFIX.replace(l, "").to_string()
        })
        .collect::<Vec<_>>()
        .join("\n")
}

pub fn theme_to_color(theme: &str) -> &'static str {
    match theme.trim().to_ascii_lowercase().as_str() {
        "yellow" => "yellow",
        "pink" => "pink",
        "blue" => "blue",
        "green" => "green",
        "purple" => "purple",
        "gray" | "grey" => "gray",
        "charcoal" => "charcoal",
        _ => "yellow",
    }
}

fn db_path(src: &Path) -> PathBuf {
    if src.is_dir() { src.join("plum.sqlite") } else { src.to_path_buf() }
}

fn as_ticks(v: ValueRef) -> Option<i64> {
    match v {
        ValueRef::Integer(i) => Some(i),
        ValueRef::Real(f) => Some(f as i64),
        ValueRef::Text(t) => std::str::from_utf8(t).ok()?.trim().parse().ok(),
        _ => None,
    }
}

fn as_text(v: ValueRef) -> Option<String> {
    match v {
        ValueRef::Text(t) => Some(String::from_utf8_lossy(t).to_string()),
        ValueRef::Integer(i) => Some(i.to_string()),
        _ => None,
    }
}

/// Read notes from a copy of the database. The original files are only ever read.
pub fn read_plum(src: &Path, include_deleted: bool) -> Result<Vec<PlumNote>> {
    let db = db_path(src);
    if !db.is_file() {
        return Err(Error::NotFound(format!("plum.sqlite not found at {}", db.display())));
    }
    let tmp = tempfile::Builder::new().prefix("teknote-plum-").tempdir()?;
    let copy = tmp.path().join("plum.sqlite");
    fs::copy(&db, &copy)?;
    for suffix in ["-wal", "-shm"] {
        let side = PathBuf::from(format!("{}{}", db.display(), suffix));
        if side.is_file() {
            fs::copy(&side, tmp.path().join(format!("plum.sqlite{suffix}")))?;
        }
    }
    let notes = {
        let conn = match Connection::open_with_flags(&copy, OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX)
            .and_then(|c| c.query_row("SELECT count(*) FROM Note", [], |r| r.get::<_, i64>(0)).map(|_| c))
        {
            Ok(c) => c,
            // Some WAL states need a writable -shm; this is our private temp copy, never the original.
            Err(_) => Connection::open(&copy)?,
        };
        let cols: Vec<String> = {
            let mut st = conn.prepare("PRAGMA table_info(Note)")?;
            let v: Vec<String> = st.query_map([], |r| r.get::<_, String>(1))?.filter_map(|r| r.ok()).collect();
            v
        };
        if cols.is_empty() {
            return Err(Error::Invalid("this database has no Note table".into()));
        }
        let want = ["Id", "Text", "Theme", "CreatedAt", "UpdatedAt", "DeletedAt"];
        let select: Vec<String> = want
            .iter()
            .map(|w| if cols.iter().any(|c| c.eq_ignore_ascii_case(w)) { format!("\"{w}\"") } else { "NULL".into() })
            .collect();
        let sql = format!("SELECT {} FROM Note", select.join(", "));
        let mut st = conn.prepare(&sql)?;
        let rows = st.query_map([], |r| {
            let deleted = as_ticks(r.get_ref(5)?).map(|t| t > 0).unwrap_or(false)
                || matches!(r.get_ref(5)?, ValueRef::Text(t) if !t.is_empty());
            Ok(PlumNote {
                id: as_text(r.get_ref(0)?).unwrap_or_default(),
                text: strip_id_prefix(&as_text(r.get_ref(1)?).unwrap_or_default()),
                theme: as_text(r.get_ref(2)?),
                created: as_ticks(r.get_ref(3)?).and_then(ticks_to_iso),
                updated: as_ticks(r.get_ref(4)?).and_then(ticks_to_iso),
                deleted,
            })
        })?;
        let mut out: Vec<PlumNote> = rows.filter_map(|r| r.ok()).filter(|n| include_deleted || !n.deleted).collect();
        out.sort_by(|a, b| a.created.cmp(&b.created));
        out
    };
    drop(tmp); // deletes the temp copy
    Ok(notes)
}

pub fn import_plum(v: &mut Vault, src: &Path, opts: &PlumOptions) -> Result<ImportReport> {
    let notes = read_plum(src, opts.include_deleted)?;
    let mut rep = ImportReport { source: db_path(src).display().to_string(), ..Default::default() };
    let inbox = v.root.join("Inbox");
    fs::create_dir_all(&inbox)?;
    for n in notes {
        let key = format!("plum:{}", n.id);
        if !n.id.is_empty() && v.index.id_by_import_key(&key).is_some() {
            rep.skipped += 1;
            continue;
        }
        let title = crate::markdown::derive_title(&n.text).unwrap_or_else(|| "Sticky note".into());
        let id = util::new_id();
        let now = util::now_iso();
        let mut fm = Mapping::new();
        frontmatter::set_str(&mut fm, "id", &id);
        frontmatter::set_str(&mut fm, "title", &title);
        frontmatter::set_str(&mut fm, "kind", "sticky");
        frontmatter::set_str(&mut fm, "created", n.created.as_deref().unwrap_or(&now));
        frontmatter::set_str(&mut fm, "updated", n.updated.as_deref().or(n.created.as_deref()).unwrap_or(&now));
        let mut tags = vec!["imported/sticky-notes".to_string()];
        if n.deleted {
            tags.push("imported/deleted".into());
        }
        frontmatter::set_tags(&mut fm, &tags);
        frontmatter::set_str(&mut fm, "color", theme_to_color(n.theme.as_deref().unwrap_or("")));
        frontmatter::set(&mut fm, "pinned", Value::Bool(false));
        frontmatter::set_str(&mut fm, "source_app", "Windows Sticky Notes");
        frontmatter::set_str(&mut fm, "import_key", &key);
        let mut body = n.text.clone();
        if !body.ends_with('\n') {
            body.push('\n');
        }
        let stem: String = format!("Sticky - {}", sanitize_file_name(&title)).chars().take(90).collect();
        let path = unique_path(&inbox, stem.trim(), ".md");
        atomic_write(&path, frontmatter::render(&fm, &body, None).as_bytes())?;
        let rel = rel_string(&v.root, &path);
        v.index_file(&rel)?;
        let mut w = StickyWindow::new(&id);
        w.open = false;
        v.set_sticky_window(&w)?;
        rep.pages_imported += 1;
    }
    write_report(v, "Windows Sticky Notes (plum.sqlite)", &mut rep)?;
    v.sync_index()?;
    Ok(rep)
}

/// Build a throwaway plum.sqlite with the classic schema (tests + --diagnose only).
pub mod fixture {
    use rusqlite::{params, Connection};
    use std::path::Path;

    pub struct FixtureNote<'a> {
        pub id: &'a str,
        pub lines: Vec<&'a str>,
        pub theme: &'a str,
        pub created_ticks: i64,
        pub updated_ticks: i64,
        pub deleted_ticks: Option<i64>,
    }

    pub fn text_with_prefixes(lines: &[&str]) -> String {
        lines
            .iter()
            .enumerate()
            .map(|(i, l)| format!("\\id={:08x}-1111-2222-3333-{:012x} {}", i + 1, i + 7, l))
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// Creates dir/plum.sqlite in WAL mode. With keep_wal, rows after the first are left in the
    /// -wal file (the returned connection keeps it from being checkpointed).
    pub fn build(dir: &Path, notes: &[FixtureNote], keep_wal: bool) -> rusqlite::Result<Option<Connection>> {
        let conn = Connection::open(dir.join("plum.sqlite"))?;
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS User (Id TEXT PRIMARY KEY, Email TEXT);
             CREATE TABLE IF NOT EXISTS Note (Text TEXT, WindowPosition TEXT, IsOpen INTEGER, IsAlwaysOnTop INTEGER,
               CreationNoteIdAnchor TEXT, Theme TEXT, IsFutureNote INTEGER, RemoteSchemaVersion INTEGER, RemoteId TEXT,
               ChangeKey TEXT, LastServerVersion TEXT, CreatedAt INTEGER, DeletedAt INTEGER, UpdatedAt INTEGER,
               Type TEXT, ParentId TEXT, Id TEXT PRIMARY KEY);
             CREATE TABLE IF NOT EXISTS Media (Id TEXT PRIMARY KEY, ParentId TEXT);",
        )?;
        let ins = |c: &Connection, n: &FixtureNote| {
            c.execute(
                "INSERT INTO Note(Text, WindowPosition, IsOpen, IsAlwaysOnTop, Theme, CreatedAt, DeletedAt, UpdatedAt, ParentId, Id)
                 VALUES(?1, 'ManagedPosition=DeviceId:\\\\?\\DISPLAY#X;Position=100,100;Size=320,320', 1, 0, ?2, ?3, ?4, ?5, 'user-1', ?6)",
                params![text_with_prefixes(&n.lines), n.theme, n.created_ticks, n.deleted_ticks, n.updated_ticks, n.id],
            )
        };
        if keep_wal {
            conn.pragma_update(None, "wal_autocheckpoint", 0)?;
            for n in notes {
                ins(&conn, n)?;
            }
            Ok(Some(conn))
        } else {
            for n in notes {
                ins(&conn, n)?;
            }
            conn.pragma_update(None, "wal_checkpoint", "TRUNCATE")?;
            drop(conn);
            Ok(None)
        }
    }

    /// 2026-12-11T14:03:11Z in .NET ticks, plus offset seconds.
    pub fn ticks_at(unix_secs: i64) -> i64 {
        (unix_secs + super::TICKS_EPOCH_OFFSET_SECS) * 10_000_000
    }
}
