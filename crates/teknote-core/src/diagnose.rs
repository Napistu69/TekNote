//! --diagnose: a self-check that runs entirely in a temp folder and needs no network.
use crate::import_md::{import_markdown_folder, MdImportOptions};
use crate::import_plum::{self, fixture};
use crate::model::{NewPage, SaveRequest};
use crate::settings::Settings;
use crate::vault::{ListScope, Vault};
use serde::Serialize;
use std::fs;
use std::path::Path;

/// Crates that would let the app talk to the network. None may be linked into the app.
pub const NETWORK_CRATES: [&str; 14] = [
    "reqwest", "ureq", "hyper", "isahc", "curl", "surf", "attohttpc", "minreq", "tauri-plugin-http",
    "tauri-plugin-updater", "sentry", "tauri-plugin-aptabase", "posthog-rs", "opentelemetry",
];

#[derive(Debug, Clone, Serialize)]
pub struct Check {
    pub name: String,
    pub ok: bool,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct Report {
    pub version: String,
    pub ok: bool,
    pub checks: Vec<Check>,
}

impl Report {
    pub fn to_text(&self) -> String {
        let mut s = format!("TekNote {} self-check\n", self.version);
        for c in &self.checks {
            s.push_str(&format!("  [{}] {} - {}\n", if c.ok { "PASS" } else { "FAIL" }, c.name, c.detail));
        }
        s.push_str(&format!("Result: {}\n", if self.ok { "ALL PASSED" } else { "SOME CHECKS FAILED" }));
        s
    }
}

/// Network crates among the crates actually linked into this build (one crate name per line).
/// The list comes from the resolved dependency graph for the build target, not the whole
/// Cargo.lock, which also lists crates Tauri only uses on Android/iOS.
pub fn network_crates_in(linked: &str) -> Vec<String> {
    let mut hits: Vec<String> = linked
        .lines()
        .map(str::trim)
        .filter(|n| NETWORK_CRATES.contains(n))
        .map(String::from)
        .collect();
    hits.sort();
    hits.dedup();
    hits
}

/// The app's Content-Security-Policy must not allow arbitrary network targets.
pub fn csp_is_locked(tauri_conf: &str) -> Result<String, String> {
    let v: serde_json::Value = serde_json::from_str(tauri_conf).map_err(|e| e.to_string())?;
    let csp = v.pointer("/app/security/csp").and_then(|c| c.as_str()).ok_or("no CSP set")?;
    let connect = csp
        .split(';')
        .map(str::trim)
        .find(|d| d.starts_with("connect-src"))
        .ok_or("no connect-src in CSP")?;
    for bad in [" *", " https:", " http:", " ws:", " wss:", " data:"] {
        if format!("{connect} ").contains(&format!("{bad} ")) {
            return Err(format!("connect-src allows '{}'", bad.trim()));
        }
    }
    Ok(connect.to_string())
}

fn check(checks: &mut Vec<Check>, name: &str, f: impl FnOnce() -> Result<String, String>) {
    let (ok, detail) = match std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)) {
        Ok(Ok(d)) => (true, d),
        Ok(Err(e)) => (false, e),
        Err(_) => (false, "panicked".into()),
    };
    checks.push(Check { name: name.into(), ok, detail });
}

fn e2s<E: std::fmt::Display>(e: E) -> String {
    e.to_string()
}

pub fn run(linked_crates: &str, tauri_conf: &str) -> Report {
    let mut checks = Vec::new();
    let tmp = match tempfile::Builder::new().prefix("teknote-diagnose-").tempdir() {
        Ok(t) => t,
        Err(e) => {
            return Report { version: crate::VERSION.into(), ok: false, checks: vec![Check { name: "temp folder".into(), ok: false, detail: e.to_string() }] }
        }
    };
    let root = tmp.path().join("Vault");
    let local = tmp.path().join("local");

    check(&mut checks, "vault create + write + read", || {
        let mut v = Vault::create(&root, &local).map_err(e2s)?;
        for i in 0..20 {
            v.create_page(&NewPage {
                title: format!("Diag page {i}"),
                notebook: Some("Diag".into()),
                section: Some("Checks".into()),
                body: format!("Body {i} with word zebra{i} #diag\n"),
                ..Default::default()
            })
            .map_err(e2s)?;
        }
        let n = v.list(&ListScope::Notebook { name: "Diag".into() }).len();
        if n != 20 {
            return Err(format!("expected 20 pages, found {n}"));
        }
        let tmp_left = walkdir::WalkDir::new(&root).into_iter().filter_map(|e| e.ok()).filter(|e| e.file_name().to_string_lossy().contains(".tmp-")).count();
        if tmp_left > 0 {
            return Err(format!("{tmp_left} temp files left behind"));
        }
        Ok("20 pages written atomically and read back".into())
    });

    check(&mut checks, "FTS5 search + saved-search query", || {
        let v = Vault::open(&root, &local).map_err(e2s)?;
        if !v.index.fts5_available() {
            return Err("FTS5 is not available".into());
        }
        let hits = v.search("zebra7", 10).map_err(e2s)?;
        if hits.len() != 1 {
            return Err(format!("free text: expected 1 hit, got {}", hits.len()));
        }
        let hits = v.search("tag:diag notebook:Diag -zebra3", 50).map_err(e2s)?;
        if hits.len() != 19 {
            return Err(format!("filters: expected 19 hits, got {}", hits.len()));
        }
        Ok("free text, tag:, notebook:, -exclude all correct".into())
    });

    check(&mut checks, "delete index + rebuild from files", || {
        let index_path = { Vault::open(&root, &local).map_err(e2s)?.index_path() };
        fs::remove_file(&index_path).map_err(e2s)?;
        let _ = fs::remove_file(index_path.with_extension("sqlite-wal"));
        let _ = fs::remove_file(index_path.with_extension("sqlite-shm"));
        let v = Vault::open(&root, &local).map_err(e2s)?;
        let n = v.list(&ListScope::All).len();
        if !v.rebuilt_on_open || n < 20 {
            return Err(format!("rebuilt={} pages={n}", v.rebuilt_on_open));
        }
        Ok(format!("index rebuilt with {n} pages"))
    });

    check(&mut checks, "Markdown/Obsidian importer (read-only source)", || {
        let src = tmp.path().join("ObsidianSrc");
        fs::create_dir_all(src.join("Projects/ARK")).map_err(e2s)?;
        fs::write(src.join("Projects/ARK/Plan.md"), "---\ntags: [ark]\n---\nSee [[Other]] and ![[pic.png]] #todo\n").map_err(e2s)?;
        fs::write(src.join("Loose.md"), "loose note").map_err(e2s)?;
        let before = dir_fingerprint(&src);
        let mut v = Vault::open(&root, &local).map_err(e2s)?;
        let r = import_markdown_folder(&mut v, &src, &MdImportOptions::default()).map_err(e2s)?;
        if dir_fingerprint(&src) != before {
            return Err("source folder changed".into());
        }
        if r.pages_imported != 2 || r.wikilinks != 1 || r.embeds != 1 {
            return Err(format!("unexpected report {r:?}"));
        }
        Ok("2 pages, 1 wikilink, 1 embed; source untouched".into())
    });

    check(&mut checks, "Sticky Notes plum.sqlite importer (read-only source)", || {
        let src = tmp.path().join("LocalState");
        fs::create_dir_all(&src).map_err(e2s)?;
        let t = fixture::ticks_at(1_797_084_191);
        let _conn = fixture::build(
            &src,
            &[fixture::FixtureNote { id: "n1", lines: vec!["Buy milk", "and eggs"], theme: "Green", created_ticks: t, updated_ticks: t, deleted_ticks: None }],
            true,
        )
        .map_err(e2s)?;
        let before = dir_fingerprint(&src);
        let notes = import_plum::read_plum(&src, false).map_err(e2s)?;
        if dir_fingerprint(&src) != before {
            return Err("source database changed".into());
        }
        let n = notes.first().ok_or("no notes read (WAL not copied?)")?;
        if n.text != "Buy milk\nand eggs" {
            return Err(format!("prefix not stripped: {:?}", n.text));
        }
        if n.created.is_none() {
            return Err("ticks not converted".into());
        }
        Ok("WAL rows read from a temp copy, \\id prefix stripped, ticks converted".into())
    });

    check(&mut checks, "stickies survive restart", || {
        let id = {
            let mut v = Vault::open(&root, &local).map_err(e2s)?;
            let s = v.create_sticky(Some("pink"), "Diag sticky").map_err(e2s)?;
            v.save_page(&SaveRequest { id: s.summary.id.clone(), body: "Diag sticky edited".into(), base_hash: Some(s.hash.clone()), ..Default::default() }).map_err(e2s)?;
            s.summary.id
        };
        let mut v = Vault::open(&root, &local).map_err(e2s)?;
        let w = v.sticky_windows().into_iter().find(|w| w.id == id).ok_or("window state lost")?;
        let p = v.read_page(&id).map_err(e2s)?;
        if !w.open || p.body != "Diag sticky edited" || p.summary.color.as_deref() != Some("pink") {
            return Err("sticky state or text lost".into());
        }
        Ok("text, color and open state restored".into())
    });

    check(&mut checks, "no network or telemetry", || {
        if linked_crates.lines().count() < 10 {
            return Err("linked-crate list missing from this build".into());
        }
        let hits = network_crates_in(linked_crates);
        if !hits.is_empty() {
            return Err(format!("network crates linked: {}", hits.join(", ")));
        }
        let connect = csp_is_locked(tauri_conf)?;
        if Settings::default().update_check {
            return Err("update check is on by default".into());
        }
        Ok(format!(
            "no HTTP/telemetry crates among {} linked; {connect}; update check off by default",
            linked_crates.lines().count()
        ))
    });

    let ok = checks.iter().all(|c| c.ok);
    Report { version: crate::VERSION.into(), ok, checks }
}

/// Names, sizes and content hashes of every file under dir (to prove a source was not touched).
pub fn dir_fingerprint(dir: &Path) -> Vec<(String, u64, String)> {
    let mut v: Vec<(String, u64, String)> = walkdir::WalkDir::new(dir)
        .into_iter()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_file())
        .map(|e| {
            let b = fs::read(e.path()).unwrap_or_default();
            (crate::util::rel_string(dir, e.path()), b.len() as u64, crate::util::hash_bytes(&b))
        })
        .collect();
    v.sort();
    v
}
