mod common;
use common::*;
use std::fs;
use teknote_core::frontmatter;
use teknote_core::model::*;

/// Bodies the editor must never mangle: the core stores them byte-for-byte.
pub const CORPUS: &[(&str, &str)] = &[
    ("table", "| Name | Level |\n| --- | ---: |\n| Rex | 150 |\n| Ptera | 45 |\n"),
    ("nested lists", "- one\n  - two\n    - three\n- four\n\n1. a\n2. b\n   1. b.1\n"),
    ("checklist", "- [ ] feed dodos\n- [x] build ARK\n  - [ ] nested task\n"),
    ("code fence", "§§§rust\nfn main() { println!(\"#not-a-tag [[not a link]]\"); }\n§§§\n"),
    ("links and images", "[site](https://overseer.ae) and ![chart](attachments/3fa1c9d2-chart.png)\n"),
    ("wikilinks", "See [[Stat calculator]], [[Stat calculator#Mutations|mutations]] and ![[diagram.png]]\n"),
    ("quote + hr", "> wisdom\n> continues\n\n---\n\nafter\n"),
    ("unicode", "Ākāśa ॐ — ünïcødé 🜂 \n"),
    ("no trailing newline", "last line"),
    ("leading blank lines", "\n\n# Title after blanks\n"),
    ("html", "<details><summary>More</summary>hidden</details>\n"),
    ("frontmatter-looking body", "text\n---\nnot: frontmatter\n---\n"),
];

fn body(s: &str) -> String {
    s.replace('§', "§").replace("§§§", "\u{60}\u{60}\u{60}")
}

#[test]
fn frontmatter_parse_render_is_stable() {
    for (name, b) in CORPUS {
        let b = body(b);
        let mut fm = serde_yaml::Mapping::new();
        frontmatter::set_str(&mut fm, "id", "01JF3Y8ZQ9K0M7R6N2V4T8XCDE");
        frontmatter::set_str(&mut fm, "title", name);
        frontmatter::set_tags(&mut fm, &["a".into(), "b/c".into()]);
        let text = frontmatter::render(&fm, &b, None);
        let doc = frontmatter::parse(&text);
        assert_eq!(doc.body, b, "{name}");
        assert_eq!(doc.fm.as_ref(), Some(&fm), "{name}");
        let again = frontmatter::render(doc.fm.as_ref().unwrap(), &doc.body, Some(&doc));
        assert_eq!(again, text, "{name}: second save is byte-identical");
    }
}

#[test]
fn files_without_or_with_broken_frontmatter_lose_nothing() {
    let d = frontmatter::parse("just text\n");
    assert!(d.fm.is_none());
    assert_eq!(d.body, "just text\n");
    let broken = "---\ntitle: [unclosed\n---\nbody\n";
    let d = frontmatter::parse(broken);
    assert!(d.fm.is_none());
    assert_eq!(d.body, broken, "broken YAML stays in the body");
    let crlf = "---\r\ntitle: Win\r\n---\r\nbody\r\n";
    let d = frontmatter::parse(crlf);
    assert_eq!(frontmatter::get_str(d.fm.as_ref().unwrap(), "title").as_deref(), Some("Win"));
    let bom = "\u{feff}---\ntitle: B\n---\nx";
    assert!(frontmatter::parse(bom).fm.is_some());
}

#[test]
fn vault_round_trip_corpus() {
    let e = env();
    let mut v = e.create();
    for (name, b) in CORPUS {
        let b = body(b);
        let p = v.create_page(&NewPage { title: name.to_string(), notebook: Some("Corpus".into()), body: b.clone(), ..Default::default() }).unwrap();
        assert_eq!(p.body, b, "{name}: create");
        let out = v.save_page(&SaveRequest { id: p.summary.id.clone(), body: b.clone(), base_hash: Some(p.hash.clone()), ..Default::default() }).unwrap();
        assert_eq!(out.page.body, b, "{name}: save");
        let before = fs::read(e.path(&out.page.summary.path)).unwrap();
        // Saving unchanged content does not rewrite the file.
        let out2 = v.save_page(&SaveRequest { id: p.summary.id.clone(), body: b.clone(), base_hash: Some(out.page.hash.clone()), ..Default::default() }).unwrap();
        assert_eq!(fs::read(e.path(&out2.page.summary.path)).unwrap(), before, "{name}: no-op save");
        drop(out2);
    }
    // Reopen: everything reads back identically.
    drop(v);
    let mut v = e.open();
    for s in v.list(&teknote_core::ListScope::Notebook { name: "Corpus".into() }) {
        let p = v.read_page(&s.id).unwrap();
        let expect = CORPUS.iter().find(|(n, _)| *n == s.title).map(|(_, b)| body(b)).unwrap();
        assert_eq!(p.body, expect, "{}", s.title);
    }
}

#[test]
fn code_fences_do_not_create_tags_or_links() {
    let e = env();
    let mut v = e.create();
    let b = body(CORPUS.iter().find(|(n, _)| *n == "code fence").unwrap().1);
    let p = v.create_page(&NewPage { title: "Code".into(), body: b, ..Default::default() }).unwrap();
    assert!(p.summary.tags.is_empty());
    assert_eq!(v.search("has:link", 5).unwrap().len(), 0);
}
