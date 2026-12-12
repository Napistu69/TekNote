//! Saved-search query language v1.
//!
//! free text, "quoted phrases", -exclude, -"excluded phrase", and filters:
//! tag: notebook: section: kind: is:sticky is:pinned has:attachment source:
//! created:>2026-01-01 updated:<=2026-12-31. A "-" before a filter negates it.
//! The same cases are checked against the TypeScript parser (tests/query-cases.json).
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Filter {
    pub key: String,
    pub op: String,
    pub value: String,
    pub negate: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct Query {
    pub terms: Vec<String>,
    pub phrases: Vec<String>,
    pub exclude: Vec<String>,
    pub filters: Vec<Filter>,
}

impl Query {
    pub fn is_empty(&self) -> bool {
        self.terms.is_empty() && self.phrases.is_empty() && self.exclude.is_empty() && self.filters.is_empty()
    }
}

const KEYS: [&str; 9] = ["tag", "notebook", "section", "kind", "is", "has", "created", "updated", "source"];

/// Split on whitespace, keeping "quoted text" (also after key: or -) as one token.
/// Returns (token, had_quotes).
fn tokenize(input: &str) -> Vec<(String, bool)> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut quoted = false;
    let mut in_q = false;
    for ch in input.chars() {
        if ch == '"' {
            in_q = !in_q;
            quoted = true;
            continue;
        }
        if ch.is_whitespace() && !in_q {
            if !cur.is_empty() {
                out.push((std::mem::take(&mut cur), quoted));
            }
            quoted = false;
            continue;
        }
        cur.push(ch);
    }
    if !cur.is_empty() {
        out.push((cur, quoted));
    }
    out
}

pub fn parse(input: &str) -> Query {
    let mut q = Query::default();
    for (tok, quoted) in tokenize(input) {
        let (negate, body) = match tok.strip_prefix('-') {
            Some(rest) if !rest.is_empty() => (true, rest.to_string()),
            _ => (false, tok.clone()),
        };
        if let Some((k, v)) = body.split_once(':') {
            let key = k.to_ascii_lowercase();
            if KEYS.contains(&key.as_str()) && !v.is_empty() {
                let (op, value) = split_op(&key, v);
                let lower = value.to_ascii_lowercase();
                let (key, op, value) = match (key.as_str(), lower.as_str()) {
                    ("is", "sticky") | ("is", "page") | ("is", "canvas") => ("kind".to_string(), "=".to_string(), lower),
                    ("is", "pinned") => ("pinned".to_string(), "=".to_string(), "true".to_string()),
                    ("kind", _) | ("has", _) | ("is", _) => (key.clone(), op, lower),
                    _ => (key.clone(), op, value),
                };
                q.filters.push(Filter { key, op, value, negate });
                continue;
            }
        }
        if negate {
            q.exclude.push(body);
        } else if quoted {
            q.phrases.push(body);
        } else {
            q.terms.push(body);
        }
    }
    q
}

fn split_op(key: &str, v: &str) -> (String, String) {
    if key == "created" || key == "updated" {
        for op in [">=", "<=", ">", "<", "="] {
            if let Some(rest) = v.strip_prefix(op) {
                return (op.to_string(), rest.to_string());
            }
        }
    }
    ("=".to_string(), v.to_string())
}

/// Quote one FTS5 string literal.
pub fn fts_quote(s: &str) -> String {
    format!("\"{}\"", s.replace('"', "\"\""))
}

/// FTS5 MATCH expression for the positive part (terms as prefixes, phrases exact).
pub fn fts_positive(q: &Query) -> Option<String> {
    let mut parts: Vec<String> = q
        .terms
        .iter()
        .filter(|t| t.chars().any(|c| c.is_alphanumeric()))
        .map(|t| format!("{}*", fts_quote(t)))
        .collect();
    parts.extend(q.phrases.iter().filter(|p| p.chars().any(|c| c.is_alphanumeric())).map(|p| fts_quote(p)));
    if parts.is_empty() { None } else { Some(parts.join(" ")) }
}

pub fn fts_negative(q: &Query) -> Option<String> {
    let parts: Vec<String> = q
        .exclude
        .iter()
        .filter(|t| t.chars().any(|c| c.is_alphanumeric()))
        .map(|t| fts_quote(t))
        .collect();
    if parts.is_empty() { None } else { Some(parts.join(" OR ")) }
}
