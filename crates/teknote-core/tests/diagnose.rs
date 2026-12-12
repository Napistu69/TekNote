use teknote_core::diagnose::{csp_is_locked, network_crates_in};

#[test]
fn network_crate_in_linked_list_is_caught() {
    let linked = "serde\nreqwest\ntauri\nhyper\nreqwest\n";
    assert_eq!(network_crates_in(linked), vec!["hyper".to_string(), "reqwest".to_string()]);
    assert!(network_crates_in("serde\ntauri\nrusqlite").is_empty());
}

#[test]
fn shipped_csp_is_locked() {
    let conf = include_str!("../../../src-tauri/tauri.conf.json");
    assert!(csp_is_locked(conf).is_ok());
    let open = r#"{"app":{"security":{"csp":"default-src 'self'; connect-src *"}}}"#;
    assert!(csp_is_locked(open).is_err());
}
