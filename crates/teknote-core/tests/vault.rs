mod common;
use common::*;
use std::fs;
use teknote_core::model::*;
use teknote_core::ListScope;

fn page(title: &str, nb: &str, sec: &str, body: &str) -> NewPage {
    NewPage { title: title.into(), notebook: Some(nb.into()), section: Some(sec.into()), body: body.into(), ..Default::default() }
}

#[test]
fn create_and_open_vault_layout() {
    let e = env();
    let v = e.create();
    for d in ["Inbox", "Notebooks", "attachments", ".trash", ".tekvault"] {
        assert!(e.root.join(d).is_dir(), "{d} missing");
    }
    assert!(e.root.join(".tekvault/vault.json").is_file());
    assert!(e.root.join(".tekvault/searches.json").is_file());
    // The index is machine-local, never inside the synced vault.
    assert!(v.index_path().starts_with(&e.local));
    assert!(!v.index_path().starts_with(&e.root));
    let id = v.meta.vault_id.clone();
    drop(v);
    let v2 = e.open();
    assert_eq!(v2.meta.vault_id, id, "create is idempotent / open keeps identity");
    let v3 = teknote_core::Vault::create(&e.root, &e.local).unwrap();
    assert_eq!(v3.meta.vault_id, id);
    assert!(teknote_core::Vault::open(&e.tmp.path().join("nope"), &e.local).is_err());
}

#[test]
fn page_file_format_matches_brief() {
    let e = env();
    let mut v = e.create();
    let p = v.create_page(&page("Stat calculator", "ARK", "Breeding", "Hello #ark\n")).unwrap();
    assert_eq!(p.summary.path, "Notebooks/ARK/Breeding/Stat calculator.md");
    let text = fs::read_to_string(e.path(&p.summary.path)).unwrap();
    assert!(text.starts_with("---\nid: "), "{text}");
    for k in ["title: Stat calculator", "kind: page", "created: ", "updated: "] {
        assert!(text.contains(k), "missing {k} in {text}");
    }
    assert!(!text.contains('\r') && !text.starts_with('\u{feff}'));
    assert_eq!(p.summary.notebook.as_deref(), Some("ARK"));
    assert_eq!(p.summary.section.as_deref(), Some("Breeding"));
    assert_eq!(p.summary.tags, vec!["ark".to_string()]);
    assert_eq!(p.summary.id.len(), 26, "ULID id");

    // Subpage lives in a folder with the same name as its parent.
    let sub = v
        .create_page(&NewPage { title: "Mutation notes".into(), parent_id: Some(p.summary.id.clone()), body: "x".into(), ..Default::default() })
        .unwrap();
    assert_eq!(sub.summary.path, "Notebooks/ARK/Breeding/Stat calculator/Mutation notes.md");
    assert_eq!(sub.summary.parent_path.as_deref(), Some("Notebooks/ARK/Breeding/Stat calculator.md"));
    assert_eq!(sub.summary.section.as_deref(), Some("Breeding"));
    let tree = v.tree();
    let ark = tree.notebooks.iter().find(|n| n.name == "ARK").unwrap();
    let sec = ark.sections.iter().find(|s| s.name == "Breeding").unwrap();
    assert_eq!(sec.pages.len(), 1);
    assert_eq!(sec.pages[0].children.len(), 1);
    assert_eq!(sec.pages[0].children[0].title, "Mutation notes");
}

#[test]
fn unknown_frontmatter_keys_survive_save() {
    let e = env();
    let mut v = e.create();
    write(&e.path("Inbox/Foreign.md"), "---\nid: 01JF3Y8ZQ9K0M7R6N2V4T8XCDE\ntitle: Foreign\naliases: [x, y]\ncustom_tool:\n  nested: 42\n---\nBody\n");
    v.sync_index().unwrap();
    let p = v.read_page("01JF3Y8ZQ9K0M7R6N2V4T8XCDE").unwrap();
    v.save_page(&SaveRequest { id: p.summary.id.clone(), body: "Body 2\n".into(), base_hash: Some(p.hash), ..Default::default() }).unwrap();
    let text = fs::read_to_string(e.path("Inbox/Foreign.md")).unwrap();
    assert!(text.contains("aliases:") && text.contains("- x") && text.contains("nested: 42"), "{text}");
    assert!(text.ends_with("---\nBody 2\n"));
    assert!(text.find("id:").unwrap() < text.find("aliases:").unwrap(), "key order kept");
}

#[test]
fn scale_200_notes_close_reopen() {
    let e = env();
    {
        let mut v = e.create();
        for i in 0..200 {
            let nb = format!("NB{}", i % 4);
            v.create_page(&page(&format!("Note {i:03}"), &nb, "S", &format!("Content number {i} kiwi{i}\n"))).unwrap();
        }
        assert_eq!(v.list(&ListScope::All).len(), 200);
    }
    let v = e.open();
    assert!(!v.rebuilt_on_open);
    assert_eq!(v.list(&ListScope::All).len(), 200);
    assert_eq!(v.list(&ListScope::Notebook { name: "NB2".into() }).len(), 50);
    assert_eq!(v.search("kiwi137", 10).unwrap().len(), 1);
    assert_eq!(v.search("content", 500).unwrap().len(), 200);
    assert_eq!(v.tree().notebooks.len(), 4);
}

#[test]
fn external_edit_is_picked_up() {
    let e = env();
    let mut v = e.create();
    let p = v.create_page(&page("Shopping", "Home", "Lists", "apples\n")).unwrap();
    tick();
    let path = e.path(&p.summary.path);
    let text = fs::read_to_string(&path).unwrap().replace("apples", "bananas mango");
    fs::write(&path, text).unwrap();
    let stats = v.sync_index().unwrap();
    assert_eq!(stats.changed, vec![p.summary.path.clone()]);
    assert_eq!(v.search("mango", 10).unwrap().len(), 1);
    assert_eq!(v.search("apples", 10).unwrap().len(), 0);
    // A brand-new file dropped in by a sync tool.
    write(&e.path("Notebooks/Home/Lists/From phone.md"), "synced from phone\n");
    let stats = v.sync_index().unwrap();
    assert_eq!(stats.changed, vec!["Notebooks/Home/Lists/From phone.md".to_string()]);
    // Deleted outside the app.
    fs::remove_file(&path).unwrap();
    let stats = v.sync_index().unwrap();
    assert_eq!(stats.removed, vec![p.summary.path.clone()]);
}

#[test]
fn live_watcher_reports_external_edit() {
    use std::sync::mpsc;
    let e = env();
    let mut v = e.create();
    let p = v.create_page(&page("Watched", "W", "S", "one\n")).unwrap();
    let (tx, rx) = mpsc::channel();
    let _w = teknote_core::watcher::watch(&[e.root.clone()], std::time::Duration::from_millis(150), move |paths| {
        let _ = tx.send(paths);
    })
    .unwrap();
    std::thread::sleep(std::time::Duration::from_millis(200));
    let path = e.path(&p.summary.path);
    let text = fs::read_to_string(&path).unwrap().replace("one", "two watched-change");
    fs::write(&path, text).unwrap();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    let mut seen = Vec::new();
    while !seen.iter().any(|g: &std::path::PathBuf| g.ends_with("Watched.md")) {
        let left = deadline.saturating_duration_since(std::time::Instant::now());
        let batch = rx.recv_timeout(left).unwrap_or_else(|_| panic!("no event for Watched.md; saw {seen:?}"));
        seen.extend(batch);
    }
    v.sync_index().unwrap();
    assert_eq!(v.search("watched-change", 5).unwrap().len(), 1);
}

#[test]
fn delete_cache_and_rebuild() {
    let e = env();
    let (count, idx) = {
        let mut v = e.create();
        for i in 0..30 {
            v.create_page(&page(&format!("P{i}"), "N", "S", &format!("word{i} #t{}\n", i % 3))).unwrap();
        }
        v.save_search("Tag t1", "tag:t1").unwrap();
        (v.list(&ListScope::All).len(), v.index_path())
    };
    for ext in ["sqlite", "sqlite-wal", "sqlite-shm"] {
        let _ = fs::remove_file(idx.with_extension(ext));
    }
    assert!(!idx.exists());
    let v = e.open();
    assert!(v.rebuilt_on_open);
    assert_eq!(v.list(&ListScope::All).len(), count);
    assert_eq!(v.search("word17", 5).unwrap().len(), 1);
    assert_eq!(v.search("tag:t1", 50).unwrap().len(), 10);
    assert_eq!(v.saved_searches().len(), 1, "saved searches live in the vault, not the cache");

    // An outdated schema also triggers a rebuild.
    drop(v);
    {
        let c = rusqlite::Connection::open(&idx).unwrap();
        c.execute("UPDATE meta SET value='0' WHERE key='schema_version'", []).unwrap();
    }
    let v = e.open();
    assert!(v.rebuilt_on_open);
    assert_eq!(v.list(&ListScope::All).len(), count);
}

#[test]
fn sticky_persists_across_restart() {
    let e = env();
    let id = {
        let mut v = e.create();
        let s = v.create_sticky(Some("Blue"), "Call the vet\nTuesday").unwrap();
        assert_eq!(s.summary.kind, Kind::Sticky);
        assert_eq!(s.summary.notebook.as_deref(), Some("Inbox"));
        assert_eq!(s.summary.title, "Call the vet");
        let mut w = v.sticky_windows().into_iter().find(|w| w.id == s.summary.id).unwrap();
        w.x = Some(120.0);
        w.y = Some(340.0);
        w.collapsed = true;
        w.on_top = false;
        v.set_sticky_window(&w).unwrap();
        let out = v
            .save_page(&SaveRequest { id: s.summary.id.clone(), body: "Call the vet\nWednesday instead".into(), base_hash: Some(s.hash), ..Default::default() })
            .unwrap();
        assert!(out.conflict_copy.is_none());
        s.summary.id
    };
    let mut v = e.open();
    let w = v.sticky_windows().into_iter().find(|w| w.id == id).unwrap();
    assert_eq!((w.x, w.y, w.collapsed, w.on_top, w.open), (Some(120.0), Some(340.0), true, false, true));
    let p = v.read_page(&id).unwrap();
    assert_eq!(p.body, "Call the vet\nWednesday instead");
    assert_eq!(p.summary.color.as_deref(), Some("blue"));
    // Window geometry is machine-local, not in the vault file.
    let text = fs::read_to_string(e.path(&p.summary.path)).unwrap();
    assert!(!text.contains("340"));
    assert!(v.local_dir.join("stickies.json").is_file());
}

#[test]
fn fifty_hotkey_presses_make_fifty_stickies() {
    let e = env();
    let mut v = e.create();
    let mut ids = std::collections::HashSet::new();
    for i in 0..50 {
        let s = v.create_sticky(Some(STICKY_COLORS[i % 7]), "").unwrap();
        ids.insert(s.summary.id);
    }
    assert_eq!(ids.len(), 50);
    assert_eq!(v.list(&ListScope::Stickies).len(), 50);
    let files = fs::read_dir(e.root.join("Inbox")).unwrap().count();
    assert_eq!(files, 50, "50 distinct files, no overwrite within the same minute");
    assert_eq!(v.sticky_windows().iter().filter(|w| w.open).count(), 50);
}

#[test]
fn promote_and_demote_sticky() {
    let e = env();
    let mut v = e.create();
    let s = v.create_sticky(Some("green"), "Big idea\nmore").unwrap();
    let p = v.promote_sticky(&s.summary.id, "Ideas", Some("2026")).unwrap();
    assert_eq!(p.summary.kind, Kind::Page);
    assert_eq!(p.summary.path, "Notebooks/Ideas/2026/Big idea.md");
    assert_eq!(p.summary.id, s.summary.id, "id survives the move");
    assert!(v.sticky_windows().iter().all(|w| w.id != s.summary.id));
    let back = v.demote_to_sticky(&p.summary.id).unwrap();
    assert_eq!(back.summary.kind, Kind::Sticky);
    assert!(back.summary.path.starts_with("Inbox/"));
}

#[test]
fn trash_restore_and_30_day_purge() {
    let e = env();
    let mut v = e.create();
    let p = v.create_page(&page("Doomed", "N", "S", "bye\n")).unwrap();
    let sub = v.create_page(&NewPage { title: "Child".into(), parent_id: Some(p.summary.id.clone()), ..Default::default() }).unwrap();
    let t = v.trash_page(&p.summary.id).unwrap();
    assert!(!e.path(&p.summary.path).exists());
    assert!(e.root.join(&t.stored_path).is_file(), "kept in .trash, not deleted");
    assert_eq!(v.list(&ListScope::All).len(), 0, "trash is not indexed (subpage went with it)");
    let restored = v.restore_trash(&t.trash_id).unwrap();
    assert_eq!(restored, p.summary.path);
    assert!(v.read_page(&sub.summary.id).is_ok(), "subpage restored too");
    // Purge: an entry 31 days old goes, a fresh one stays.
    let t1 = v.trash_page(&p.summary.id).unwrap();
    let s = v.create_sticky(None, "temp").unwrap();
    let t2 = v.trash_page(&s.summary.id).unwrap();
    let manifest = e.root.join(".trash/trash.json");
    let mut list: Vec<TrashEntry> = serde_json::from_slice(&fs::read(&manifest).unwrap()).unwrap();
    for x in list.iter_mut() {
        if x.trash_id == t1.trash_id {
            x.deleted_at = (chrono::Local::now() - chrono::Duration::days(31)).to_rfc3339();
        }
    }
    fs::write(&manifest, serde_json::to_vec(&list).unwrap()).unwrap();
    drop(v);
    let v = e.open(); // purge runs on open
    let left = v.list_trash();
    assert_eq!(left.len(), 1);
    assert_eq!(left[0].trash_id, t2.trash_id);
    assert!(!e.root.join(".trash").join(&t1.trash_id).exists());
}

#[test]
fn rename_on_title_change_keeps_id_and_subpages() {
    let e = env();
    let mut v = e.create();
    let p = v.create_page(&page("Old name", "N", "S", "x\n")).unwrap();
    let c = v.create_page(&NewPage { title: "Kid".into(), parent_id: Some(p.summary.id.clone()), ..Default::default() }).unwrap();
    let out = v.save_page(&SaveRequest { id: p.summary.id.clone(), body: "x\n".into(), title: Some("New name".into()), base_hash: Some(p.hash), ..Default::default() }).unwrap();
    assert_eq!(out.page.summary.path, "Notebooks/N/S/New name.md");
    assert_eq!(out.page.summary.id, p.summary.id);
    let kid = v.read_page(&c.summary.id).unwrap();
    assert_eq!(kid.summary.path, "Notebooks/N/S/New name/Kid.md");
}

#[test]
fn attachments_saved_next_to_page() {
    let e = env();
    let mut v = e.create();
    let p = v.create_page(&page("Chart page", "ARK", "Breeding", "")).unwrap();
    let link = v.save_attachment(&p.summary.id, "chart.png", b"\x89PNG fake").unwrap();
    assert!(link.starts_with("attachments/") && link.ends_with("-chart.png"), "{link}");
    assert!(e.root.join("Notebooks/ARK/Breeding").join(&link).is_file());
    let s = v.create_sticky(None, "").unwrap();
    let link2 = v.save_attachment(&s.summary.id, "shot.png", b"img").unwrap();
    assert!(link2.starts_with("../attachments/"));
    assert!(e.root.join("Inbox").join(&link2).is_file());
    let body = format!("![chart]({link})\n");
    let out = v.save_page(&SaveRequest { id: p.summary.id.clone(), body, base_hash: Some(p.hash), ..Default::default() }).unwrap();
    assert_eq!(v.search("has:attachment", 10).unwrap().len(), 1);
    assert_eq!(out.page.summary.id, p.summary.id);
}

#[test]
fn wikilinks_resolve_by_title() {
    let e = env();
    let mut v = e.create();
    let target = v.create_page(&page("Stat calculator", "ARK", "Breeding", "")).unwrap();
    v.create_page(&page("Index", "ARK", "Breeding", "See [[Stat calculator]] and [[stat calculator|calc]]\n")).unwrap();
    assert_eq!(v.resolve_link("Stat calculator"), Some(target.summary.id.clone()));
    assert_eq!(v.resolve_link("stat calculator"), Some(target.summary.id.clone()));
    assert_eq!(v.search("has:link", 10).unwrap().len(), 1);
    assert_eq!(v.resolve_link("Nope"), None);
}
