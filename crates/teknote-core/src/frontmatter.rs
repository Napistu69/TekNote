//! YAML frontmatter + Markdown body. Unknown keys are kept in their original order.
use serde_yaml::{Mapping, Value};

#[derive(Debug, Clone, PartialEq)]
pub struct Document {
    /// Parsed frontmatter, if the file had a valid block.
    pub fm: Option<Mapping>,
    /// Exact original frontmatter text (between the fences), for byte-stable re-saves.
    pub raw_fm: Option<String>,
    pub body: String,
}

/// Split a Markdown file into frontmatter and body. A broken YAML block is left in the
/// body untouched, so nothing is ever lost.
pub fn parse(text: &str) -> Document {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let first_len = if text.starts_with("---\n") {
        4
    } else if text.starts_with("---\r\n") {
        5
    } else {
        return Document { fm: None, raw_fm: None, body: text.to_string() };
    };
    let rest = &text[first_len..];
    let mut offset = 0usize;
    for line in rest.split_inclusive('\n') {
        let trimmed = line.trim_end_matches(['\n', '\r']);
        if trimmed == "---" || trimmed == "..." {
            let raw = &rest[..offset];
            let body = &rest[offset + line.len()..];
            let parsed: Result<Value, _> = if raw.trim().is_empty() {
                Ok(Value::Mapping(Mapping::new()))
            } else {
                serde_yaml::from_str(raw)
            };
            return match parsed {
                Ok(Value::Mapping(m)) => Document {
                    fm: Some(m),
                    raw_fm: Some(raw.to_string()),
                    body: body.to_string(),
                },
                _ => Document { fm: None, raw_fm: None, body: text.to_string() },
            };
        }
        offset += line.len();
    }
    Document { fm: None, raw_fm: None, body: text.to_string() }
}

/// Render frontmatter + body. Reuses the original raw text when the mapping is unchanged.
pub fn render(fm: &Mapping, body: &str, original: Option<&Document>) -> String {
    let yaml = match original {
        Some(Document { fm: Some(old), raw_fm: Some(raw), .. }) if old == fm => raw.clone(),
        _ => {
            if fm.is_empty() {
                String::new()
            } else {
                serde_yaml::to_string(fm).unwrap_or_default()
            }
        }
    };
    let mut out = String::with_capacity(yaml.len() + body.len() + 8);
    out.push_str("---\n");
    out.push_str(&yaml);
    if !yaml.is_empty() && !yaml.ends_with('\n') {
        out.push('\n');
    }
    out.push_str("---\n");
    out.push_str(body);
    out
}

pub fn get_str(m: &Mapping, key: &str) -> Option<String> {
    match m.get(Value::String(key.into()))? {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        Value::Bool(b) => Some(b.to_string()),
        Value::Null => None,
        _ => None,
    }
}

pub fn get_bool(m: &Mapping, key: &str) -> bool {
    match m.get(Value::String(key.into())) {
        Some(Value::Bool(b)) => *b,
        Some(Value::String(s)) => s.eq_ignore_ascii_case("true") || s == "yes",
        _ => false,
    }
}

pub fn get_tags(m: &Mapping) -> Vec<String> {
    let mut out = Vec::new();
    match m.get(Value::String("tags".into())) {
        Some(Value::Sequence(seq)) => {
            for v in seq {
                match v {
                    Value::String(s) => out.push(s.clone()),
                    Value::Number(n) => out.push(n.to_string()),
                    _ => {}
                }
            }
        }
        Some(Value::String(s)) => {
            out.extend(s.split([',', ' ']).filter(|t| !t.is_empty()).map(String::from))
        }
        _ => {}
    }
    out.into_iter()
        .map(|t| t.trim_start_matches('#').trim().to_string())
        .filter(|t| !t.is_empty())
        .collect()
}

pub fn set(m: &mut Mapping, key: &str, v: Value) {
    m.insert(Value::String(key.into()), v);
}

pub fn set_str(m: &mut Mapping, key: &str, v: &str) {
    set(m, key, Value::String(v.into()));
}

pub fn set_tags(m: &mut Mapping, tags: &[String]) {
    set(m, "tags", Value::Sequence(tags.iter().map(|t| Value::String(t.clone())).collect()));
}
