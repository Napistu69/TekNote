//! Light Markdown scanning: inline #tags, [[wikilinks]], ![[embeds]], attachments, title.
//! We never rewrite the body; this only reads it.
use regex::Regex;
use std::sync::LazyLock;

static WIKI: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(!?)\[\[([^\[\]|#\n]+)(#[^\[\]|\n]*)?(\|[^\[\]\n]*)?\]\]").unwrap());
static TAG: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?:^|[\s(])#([\p{L}\p{N}_][\p{L}\p{N}_/\-]*)").unwrap());
static MDLINK: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"!?\[[^\]\n]*\]\(([^)\s]+)(?:\s+[^)]*)?\)").unwrap());
static INLINE_CODE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"`[^`\n]*`").unwrap());

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Scan {
    pub tags: Vec<String>,
    /// (target, is_embed)
    pub links: Vec<(String, bool)>,
    pub has_attachment: bool,
}

/// Body lines outside fenced code blocks, with inline code removed.
fn prose_lines(body: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut fence: Option<String> = None;
    for line in body.lines() {
        let t = line.trim_start();
        if let Some(f) = &fence {
            if t.starts_with(f.as_str()) {
                fence = None;
            }
            continue;
        }
        if t.starts_with("```") || t.starts_with("~~~") {
            fence = Some(t[..3].to_string());
            continue;
        }
        out.push(INLINE_CODE.replace_all(line, "").to_string());
    }
    out
}

pub fn scan(body: &str) -> Scan {
    let mut s = Scan::default();
    for line in prose_lines(body) {
        for c in WIKI.captures_iter(&line) {
            let embed = &c[1] == "!";
            let target = c[2].trim().to_string();
            if embed && has_file_ext(&target) && !target.to_lowercase().ends_with(".md") {
                s.has_attachment = true;
            }
            s.links.push((target, embed));
        }
        let no_wiki = WIKI.replace_all(&line, "");
        // A heading line "# Title" is not a tag: the regex needs a word char right after '#'.
        for c in TAG.captures_iter(&no_wiki) {
            let tag = c[1].trim_end_matches(['/', '-']).to_string();
            if tag.chars().all(|ch| ch.is_ascii_digit()) {
                continue; // "#1" is an issue number, not a tag
            }
            if !s.tags.contains(&tag) {
                s.tags.push(tag);
            }
        }
        for c in MDLINK.captures_iter(&no_wiki) {
            let url = &c[1];
            if !url.contains("://") && !url.starts_with('#') && !url.starts_with("mailto:") {
                let path = url.split('#').next().unwrap_or("");
                if has_file_ext(path) && !path.to_lowercase().ends_with(".md") {
                    s.has_attachment = true;
                }
            }
        }
    }
    s
}

fn has_file_ext(s: &str) -> bool {
    let name = s.rsplit('/').next().unwrap_or(s);
    match name.rsplit_once('.') {
        Some((stem, ext)) => {
            !stem.is_empty() && !ext.is_empty() && ext.len() <= 5 && ext.chars().all(|c| c.is_ascii_alphanumeric())
        }
        None => false,
    }
}

/// First Markdown heading, else first non-empty line, trimmed to 80 chars.
pub fn derive_title(body: &str) -> Option<String> {
    for line in prose_lines(body) {
        let t = line.trim();
        let t = t.trim_start_matches('#').trim();
        let t = t.trim_start_matches("- [ ]").trim_start_matches("- [x]").trim_start_matches(['-', '*', '>']).trim();
        if t.is_empty() {
            continue;
        }
        return Some(t.chars().take(80).collect());
    }
    None
}

/// Plain-ish preview text for list rows.
pub fn preview(body: &str) -> String {
    let mut out = String::new();
    for line in prose_lines(body) {
        let t = line.trim().trim_start_matches(['#', '>', '-', '*']).trim();
        if t.is_empty() {
            continue;
        }
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(t);
        if out.len() > 200 {
            break;
        }
    }
    out.chars().take(160).collect()
}
