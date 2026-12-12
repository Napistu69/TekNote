mod common;
use common::*;
use std::fs;
use teknote_core::model::*;
use teknote_core::query;

#[derive(serde::Deserialize)]
struct Case {
    input: String,
    expect: query::Query,
}

#[test]
fn query_parser_matches_shared_cases() {
    // The TypeScript parser runs the same file (src/lib/query.test.ts).
    let raw = include_str!("../../../tests/query-cases.json");
    let cases: Vec<Case> = serde_json::from_str(raw).unwrap();
    assert!(cases.len() >= 10);
    for c in cases {
        assert_eq!(query::parse(&c.input), c.expect, "input: {:?}", c.input);
    }
}

fn seed(v: &mut teknote_core::Vault) {
    let mk = |v: &mut teknote_core::Vault, t: &str, nb: &str, sec: &str, body: &str, tags: &[&str]| {
        v.create_page(&NewPage {
            title: t.into(),
            notebook: Some(nb.into()),
            section: Some(sec.into()),
            body: body.into(),
            tags: tags.iter().map(|s| s.to_string()).collect(),
            ..Default::default()
        })
        .unwrap()
    };
    mk(v, "Stat calculator", "ARK", "Breeding", "Mutation stacking and stat calc formulas", &["ark", "project/ark"]);
    mk(v, "Taming food", "ARK", "Taming", "Kibble table for raptors, quick idea list", &["ark"]);
    mk(v, "Old plan", "Life", "Plans", "The old plan was a quick idea too", &["draft"]);
    mk(v, "Garden", "Life", "Home", "Tomatoes, basil and a café visit", &["home"]);
    v.create_sticky(Some("pink"), "quick idea: buy kibble").unwrap();
}

#[test]
fn search_v1_language_end_to_end() {
    let e = env();
    let mut v = e.create();
    seed(&mut v);
    let titles = |q: &str| -> Vec<String> {
        let mut t: Vec<String> = v.search(q, 50).unwrap().into_iter().map(|s| s.title).collect();
        t.sort();
        t
    };
    assert_eq!(titles("mutation"), vec!["Stat calculator"]);
    assert_eq!(titles("mut"), vec!["Stat calculator"], "prefix match");
    assert_eq!(titles("\"quick idea\""), vec!["Old plan", "Taming food", "quick idea: buy kibble"]);
    assert_eq!(titles("\"quick idea\" -old"), vec!["Taming food", "quick idea: buy kibble"]);
    assert_eq!(titles("\"quick idea\" is:sticky"), vec!["quick idea: buy kibble"]);
    assert_eq!(titles("tag:ark"), vec!["Stat calculator", "Taming food"]);
    assert_eq!(titles("tag:project"), vec!["Stat calculator"], "nested tag parent matches child");
    assert_eq!(titles("notebook:ark -tag:project"), vec!["Taming food"]);
    assert_eq!(titles("notebook:Life section:Home"), vec!["Garden"]);
    assert_eq!(titles("cafe"), vec!["Garden"], "diacritics folded");
    assert_eq!(titles("kind:page tag:draft"), vec!["Old plan"]);
    assert_eq!(titles("created:>2000-01-01 tag:home"), vec!["Garden"]);
    assert_eq!(titles("created:<2000-01-01").len(), 0);
    assert_eq!(titles("kibble").len(), 2);
    assert_eq!(titles("Stat").first().map(String::as_str), Some("Stat calculator"), "title hits rank first");
    // Hostile input never errors.
    for q in ["\"", "\"\"", "-", "*", "AND OR NOT", "tag:", "NEAR(", "a\"b", "'; DROP TABLE pages;--"] {
        v.search(q, 10).unwrap();
    }
    let hits = v.search("formulas", 5).unwrap();
    assert!(hits[0].snippet.as_deref().unwrap_or("").contains("[formulas]"));
}

#[test]
fn saved_searches_round_trip() {
    let e = env();
    let mut v = e.create();
    seed(&mut v);
    let s = v.save_search("ARK only", "tag:ark -tag:draft").unwrap();
    assert_eq!(v.saved_searches(), vec![s.clone()]);
    let hits = v.search(&v.saved_searches()[0].query, 10).unwrap();
    assert_eq!(hits.len(), 2);
    let raw = fs::read_to_string(e.root.join(".tekvault/searches.json")).unwrap();
    assert!(raw.contains("tag:ark -tag:draft"));
    v.delete_search(&s.id).unwrap();
    assert!(v.saved_searches().is_empty());
}

#[test]
fn tags_list_counts_frontmatter_and_inline() {
    let e = env();
    let mut v = e.create();
    seed(&mut v);
    v.create_page(&NewPage { title: "Inline".into(), body: "text with #ark and #todo, not a # heading, not #42\n".into(), ..Default::default() }).unwrap();
    let tags = v.tags();
    let get = |t: &str| tags.iter().find(|x| x.tag == t).map(|x| x.count);
    assert_eq!(get("ark"), Some(3));
    assert_eq!(get("todo"), Some(1));
    assert_eq!(get("42"), None);
}
