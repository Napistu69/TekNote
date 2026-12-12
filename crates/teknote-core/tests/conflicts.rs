mod common;
use common::*;
use std::fs;
use teknote_core::conflict::classify;
use teknote_core::model::*;
use teknote_core::ListScope;

#[test]
fn classify_known_patterns() {
    let c = classify("Plan.sync-conflict-20261211-090311-ABCDEF7.md").unwrap();
    assert_eq!((c.original_name.as_str(), c.pattern), ("Plan.md", "syncthing"));
    let c = classify("Plan (conflict DESKTOP-1 20261211-090311).md").unwrap();
    assert_eq!((c.original_name.as_str(), c.pattern), ("Plan.md", "conflict-copy"));
    let c = classify("Plan (Weaver's conflicted copy 2026-12-11).md").unwrap();
    assert_eq!(c.original_name, "Plan.md");
    let c = classify("Plan (1).md").unwrap();
    assert!(c.needs_original);
    assert!(classify("Plan.md").is_none());
    assert!(classify("Meeting (notes).md").is_none());
}

#[test]
fn save_never_overwrites_a_file_changed_on_disk() {
    let e = env();
    let mut v = e.create();
    let p = v.create_page(&NewPage { title: "Shared".into(), notebook: Some("N".into()), body: "v1\n".into(), ..Default::default() }).unwrap();
    // Another device's edit arrives through the sync folder after the editor loaded v1.
    tick();
    let path = e.path(&p.summary.path);
    let theirs = fs::read_to_string(&path).unwrap().replace("v1", "theirs");
    fs::write(&path, &theirs).unwrap();
    let out = v.save_page(&SaveRequest { id: p.summary.id.clone(), body: "mine\n".into(), base_hash: Some(p.hash.clone()), ..Default::default() }).unwrap();
    let copy = out.conflict_copy.expect("conflict copy");
    assert!(copy.contains("(conflict "), "{copy}");
    assert_eq!(fs::read_to_string(&path).unwrap(), theirs, "original untouched");
    assert!(fs::read_to_string(e.path(&copy)).unwrap().ends_with("mine\n"));
    assert_eq!(out.page.body, "theirs\n");
    let conflicts = v.conflicts();
    assert_eq!(conflicts.len(), 1);
    assert_eq!(conflicts[0].original.as_deref(), Some(p.summary.path.as_str()));
    assert_eq!(v.list(&ListScope::All).len(), 1, "conflict copies are not shown as extra pages");
}

#[test]
fn sync_tool_conflict_copies_are_detected_not_deleted() {
    let e = env();
    let mut v = e.create();
    write(&e.path("Notebooks/N/Plan.md"), "plan\n");
    write(&e.path("Notebooks/N/Plan.sync-conflict-20261211-090311-ABCDEF7.md"), "plan b\n");
    write(&e.path("Notebooks/N/Plan (1).md"), "plan c\n");
    write(&e.path("Notebooks/N/Chapter (1).md"), "a real page named with (1)\n");
    v.sync_index().unwrap();
    let c = v.conflicts();
    assert_eq!(c.len(), 2, "{c:?}");
    let titles: Vec<String> = v.list(&ListScope::All).into_iter().map(|p| p.title).collect();
    assert!(titles.contains(&"Chapter (1)".to_string()), "no original -> a normal page");
    assert!(e.path("Notebooks/N/Plan.sync-conflict-20261211-090311-ABCDEF7.md").exists());
}

#[test]
fn atomic_write_leaves_no_temp_files() {
    let e = env();
    let mut v = e.create();
    let p = v.create_page(&NewPage { title: "A".into(), body: "1".into(), ..Default::default() }).unwrap();
    let mut hash = p.hash;
    for i in 0..20 {
        let out = v.save_page(&SaveRequest { id: p.summary.id.clone(), body: format!("{i}"), base_hash: Some(hash.clone()), ..Default::default() }).unwrap();
        assert!(out.conflict_copy.is_none());
        hash = out.page.hash;
    }
    let tmp = walkdir::WalkDir::new(&e.root).into_iter().filter_map(|x| x.ok()).filter(|x| x.file_name().to_string_lossy().contains(".tmp-")).count();
    assert_eq!(tmp, 0);
}
