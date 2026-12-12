mod common;
use common::*;
use std::fs;
use teknote_core::diagnose::dir_fingerprint;
use teknote_core::import_md::*;
use teknote_core::import_plum::{self, fixture, fixture::FixtureNote, PlumOptions};
use teknote_core::model::*;
use teknote_core::ListScope;

fn obsidian(dir: &std::path::Path) {
    write(&dir.join("Projects/ARK/Plan.md"), "---\ntags: [ark, plan]\ncssclass: wide\n---\n# Plan\nSee [[Taming]] and ![[diagram.png]] #todo\n");
    write(&dir.join("Projects/ARK/Taming.md"), "Raptors need [[Plan|the plan]].\n");
    write(&dir.join("Projects/ARK/diagram.png"), "PNGDATA");
    write(&dir.join("Projects/Notes/Deep/Deeper.md"), "deep note #nested/tag\n");
    write(&dir.join("Daily.md"), "loose daily note\n");
    write(&dir.join("cover.jpg"), "JPG");
    write(&dir.join(".obsidian/workspace.json"), "{}");
    write(&dir.join(".trash/old.md"), "obsidian trash");
}

#[test]
fn markdown_copy_in_first_level_notebooks() {
    let e = env();
    let src = e.tmp.path().join("Obsidian Vault");
    obsidian(&src);
    let before = dir_fingerprint(&src);
    let mut v = e.create();
    let rep = import_markdown_folder(&mut v, &src, &MdImportOptions::default()).unwrap();
    assert_eq!(dir_fingerprint(&src), before, "source untouched");
    assert_eq!(rep.pages_imported, 4);
    assert_eq!(rep.files_copied, 2);
    assert_eq!((rep.wikilinks, rep.embeds), (2, 1));
    assert!(e.path("Notebooks/Projects/ARK/Plan.md").is_file());
    assert!(e.path("Notebooks/Projects/ARK/diagram.png").is_file());
    assert!(e.path("Inbox/Daily.md").is_file());
    assert!(e.path("attachments/cover.jpg").is_file());
    assert!(!e.root.join("Notebooks/.obsidian").exists());
    // Frontmatter and body kept byte-for-byte (no ids added unless allowed).
    assert_eq!(fs::read(e.path("Notebooks/Projects/ARK/Plan.md")).unwrap(), fs::read(src.join("Projects/ARK/Plan.md")).unwrap());
    let plan = v.search("tag:plan", 5).unwrap();
    assert_eq!(plan.len(), 1);
    assert_eq!(plan[0].notebook.as_deref(), Some("Projects"));
    assert_eq!(plan[0].section.as_deref(), Some("ARK"));
    assert!(plan[0].tags.contains(&"todo".to_string()));
    assert_eq!(v.search("tag:nested", 5).unwrap().len(), 1);
    assert_eq!(v.search("has:attachment", 5).unwrap().len(), 1);
    assert_eq!(v.resolve_link("Taming").is_some(), true);
    let report = rep.report_path.unwrap();
    assert!(report.starts_with("Inbox/Import report "));
    assert!(fs::read_to_string(e.path(&report)).unwrap().contains("Pages imported: 4"));
}

#[test]
fn markdown_copy_source_as_notebook_with_ids() {
    let e = env();
    let src = e.tmp.path().join("Obsidian Vault");
    obsidian(&src);
    let before = dir_fingerprint(&src);
    let mut v = e.create();
    let opts = MdImportOptions { mode: MdImportMode::Copy, layout: MdLayout::SourceAsNotebook, assign_ids: true };
    import_markdown_folder(&mut v, &src, &opts).unwrap();
    assert_eq!(dir_fingerprint(&src), before);
    let t = fs::read_to_string(e.path("Notebooks/Obsidian Vault/Projects/ARK/Plan.md")).unwrap();
    assert!(t.starts_with("---\nid: "), "{t}");
    assert!(t.contains("cssclass: wide") && t.contains("# Plan\nSee [[Taming]]"), "unknown keys and links preserved");
    assert!(e.path("Notebooks/Obsidian Vault/Daily.md").is_file());
    let nb = v.list(&ListScope::Notebook { name: "Obsidian Vault".into() });
    assert_eq!(nb.len(), 4);
    assert!(nb.iter().all(|p| p.id.len() == 26));
}

#[test]
fn markdown_index_in_place_is_read_only() {
    let e = env();
    let src = e.tmp.path().join("Linked");
    obsidian(&src);
    let before = dir_fingerprint(&src);
    let mut v = e.create();
    let opts = MdImportOptions { mode: MdImportMode::Link, ..Default::default() };
    let rep = import_markdown_folder(&mut v, &src, &opts).unwrap();
    assert_eq!(rep.pages_imported, 4);
    let pages: Vec<PageSummary> = v.list(&ListScope::All).into_iter().filter(|p| p.readonly).collect();
    assert_eq!(pages.len(), 4);
    let p = &pages[0];
    let full = v.read_page(&p.id).unwrap();
    assert!(v.save_page(&SaveRequest { id: p.id.clone(), body: "x".into(), base_hash: Some(full.hash), ..Default::default() }).is_err());
    assert!(v.trash_page(&p.id).is_err());
    assert_eq!(dir_fingerprint(&src), before, "nothing written to a linked folder");
    assert!(v.tree().notebooks.iter().any(|n| n.linked && n.name == "Linked"));
    // Reopen keeps the link and the pages.
    drop(v);
    let v = e.open();
    assert_eq!(v.list(&ListScope::All).iter().filter(|p| p.readonly).count(), 4);
}

const T0: i64 = 1_797_084_191; // 2026-12-11T14:03:11Z

fn plum_notes() -> Vec<FixtureNote<'static>> {
    vec![
        FixtureNote { id: "a1", lines: vec!["Buy milk", "and eggs"], theme: "Yellow", created_ticks: fixture::ticks_at(T0), updated_ticks: fixture::ticks_at(T0 + 60), deleted_ticks: None },
        FixtureNote { id: "b2", lines: vec!["Call vet"], theme: "Charcoal", created_ticks: fixture::ticks_at(T0 + 3600), updated_ticks: fixture::ticks_at(T0 + 3600), deleted_ticks: None },
        FixtureNote { id: "c3", lines: vec!["Old deleted note"], theme: "Pink", created_ticks: fixture::ticks_at(T0 - 86400), updated_ticks: fixture::ticks_at(T0 - 86400), deleted_ticks: Some(fixture::ticks_at(T0 - 3600)) },
        FixtureNote { id: "d4", lines: vec!["Grey spelled", "", "with blank line"], theme: "Gray", created_ticks: fixture::ticks_at(T0 + 7200), updated_ticks: fixture::ticks_at(T0 + 7200), deleted_ticks: None },
    ]
}

#[test]
fn ticks_and_prefix_helpers() {
    let iso = import_plum::ticks_to_iso(fixture::ticks_at(T0)).unwrap();
    let dt = chrono::DateTime::parse_from_rfc3339(&iso).unwrap();
    assert_eq!(dt.timestamp(), T0);
    assert_eq!(import_plum::ticks_to_iso(0), None);
    assert_eq!(import_plum::strip_id_prefix("\\id=12345678-1234-1234-1234-1234567890ab Hello\n\\id=12345678-1234-1234-1234-1234567890ac World"), "Hello\nWorld");
    assert_eq!(import_plum::strip_id_prefix("no prefix"), "no prefix");
    let line = "\\id=12345678-1234-1234-1234-1234567890ab X";
    assert_eq!(line.len() - 1, 41, "the prefix is exactly 41 characters");
    for (t, c) in [("Yellow", "yellow"), ("Pink", "pink"), ("Blue", "blue"), ("Green", "green"), ("Purple", "purple"), ("Gray", "gray"), ("Charcoal", "charcoal"), ("???", "yellow")] {
        assert_eq!(import_plum::theme_to_color(t), c);
    }
}

#[test]
fn plum_import_reads_wal_from_temp_copy_and_never_touches_original() {
    let e = env();
    let state = e.tmp.path().join("LocalState");
    fs::create_dir_all(&state).unwrap();
    // Keep the connection open so the rows live only in plum.sqlite-wal, like a running app.
    let conn = fixture::build(&state, &plum_notes(), true).unwrap();
    assert!(state.join("plum.sqlite-wal").is_file());
    let before = dir_fingerprint(&state);
    let mut v = e.create();
    let rep = import_plum::import_plum(&mut v, &state, &PlumOptions::default()).unwrap();
    assert_eq!(dir_fingerprint(&state), before, "original database files byte-identical");
    assert_eq!(rep.pages_imported, 3, "deleted note skipped by default");
    let stickies = v.list(&ListScope::Stickies);
    assert_eq!(stickies.len(), 3);
    let milk = stickies.iter().find(|s| s.title == "Buy milk").unwrap();
    let full = v.read_page(&milk.id).unwrap();
    assert_eq!(full.body, "Buy milk\nand eggs\n");
    assert!(!full.body.contains("\\id="));
    assert_eq!(milk.color.as_deref(), Some("yellow"));
    assert_eq!(chrono::DateTime::parse_from_rfc3339(&milk.created).unwrap().timestamp(), T0);
    assert_eq!(chrono::DateTime::parse_from_rfc3339(&milk.updated).unwrap().timestamp(), T0 + 60);
    assert_eq!(stickies.iter().find(|s| s.title == "Call vet").unwrap().color.as_deref(), Some("charcoal"));
    let grey = v.read_page(&stickies.iter().find(|s| s.title == "Grey spelled").unwrap().id).unwrap();
    assert_eq!(grey.body, "Grey spelled\n\nwith blank line\n");
    assert_eq!(grey.summary.color.as_deref(), Some("gray"));
    // No temp copies left behind.
    let leftovers = fs::read_dir(std::env::temp_dir()).unwrap().filter_map(|e| e.ok()).filter(|e| e.file_name().to_string_lossy().starts_with("teknote-plum-")).count();
    assert_eq!(leftovers, 0);
    // Re-import is idempotent.
    let rep2 = import_plum::import_plum(&mut v, &state, &PlumOptions::default()).unwrap();
    assert_eq!((rep2.pages_imported, rep2.skipped), (0, 3));
    drop(conn);
}

#[test]
fn plum_import_include_deleted_option() {
    let e = env();
    let state = e.tmp.path().join("LocalState");
    fs::create_dir_all(&state).unwrap();
    fixture::build(&state, &plum_notes(), false).unwrap();
    let mut v = e.create();
    let rep = import_plum::import_plum(&mut v, &state.join("plum.sqlite"), &PlumOptions { include_deleted: true }).unwrap();
    assert_eq!(rep.pages_imported, 4);
    let del = v.search("tag:imported/deleted", 5).unwrap();
    assert_eq!(del.len(), 1);
    assert_eq!(del[0].title, "Old deleted note");
}

#[test]
fn plum_import_errors_cleanly() {
    let e = env();
    let mut v = e.create();
    assert!(import_plum::import_plum(&mut v, &e.tmp.path().join("missing"), &PlumOptions::default()).is_err());
    let bad = e.tmp.path().join("bad");
    fs::create_dir_all(&bad).unwrap();
    fs::write(bad.join("plum.sqlite"), "not a database").unwrap();
    assert!(import_plum::import_plum(&mut v, &bad, &PlumOptions::default()).is_err());
}
