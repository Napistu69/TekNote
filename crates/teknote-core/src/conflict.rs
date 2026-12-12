//! Recognise conflict copies made by sync tools (and by TekNote itself).
use regex::Regex;
use std::sync::LazyLock;

static SYNCTHING: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(.*)\.sync-conflict-\d{8}-\d{6}-[A-Za-z0-9]+(\.[^.]+)?$").unwrap());
static CONFLICT_PAREN: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)^(.*?) \((?:[^)]*conflicted copy[^)]*|conflict[^)]*)\)(\.[^.]+)?$").unwrap());
static NUMBERED: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(.*) \((\d{1,3})\)(\.[^.]+)?$").unwrap());

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Classified {
    pub original_name: String,
    pub pattern: &'static str,
    /// Numbered copies like "Note (1).md" only count when "Note.md" exists next to them.
    pub needs_original: bool,
}

pub fn classify(file_name: &str) -> Option<Classified> {
    if let Some(c) = SYNCTHING.captures(file_name) {
        let ext = c.get(2).map(|m| m.as_str()).unwrap_or("");
        return Some(Classified { original_name: format!("{}{}", &c[1], ext), pattern: "syncthing", needs_original: false });
    }
    if let Some(c) = CONFLICT_PAREN.captures(file_name) {
        let ext = c.get(2).map(|m| m.as_str()).unwrap_or("");
        return Some(Classified { original_name: format!("{}{}", &c[1], ext), pattern: "conflict-copy", needs_original: false });
    }
    if let Some(c) = NUMBERED.captures(file_name) {
        let ext = c.get(3).map(|m| m.as_str()).unwrap_or("");
        return Some(Classified { original_name: format!("{}{}", &c[1], ext), pattern: "numbered-copy", needs_original: true });
    }
    None
}

/// File name TekNote uses when it refuses to overwrite a changed file.
pub fn conflict_copy_name(stem: &str, device: &str, when: &chrono::DateTime<chrono::Local>) -> String {
    format!("{} (conflict {} {}).md", stem, device, when.format("%Y%m%d-%H%M%S"))
}
