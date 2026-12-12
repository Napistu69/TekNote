//! Data shapes shared with the UI (serialised camelCase).
use serde::{Deserialize, Serialize};

pub const STICKY_COLORS: [&str; 7] = ["yellow", "pink", "blue", "green", "purple", "gray", "charcoal"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Page,
    Sticky,
    Canvas,
}

impl Kind {
    pub fn as_str(&self) -> &'static str {
        match self {
            Kind::Page => "page",
            Kind::Sticky => "sticky",
            Kind::Canvas => "canvas",
        }
    }
    pub fn parse(s: &str) -> Kind {
        match s.to_ascii_lowercase().as_str() {
            "sticky" => Kind::Sticky,
            "canvas" => Kind::Canvas,
            _ => Kind::Page,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PageSummary {
    pub id: String,
    pub path: String,
    pub title: String,
    pub kind: Kind,
    /// "Inbox" for inbox items, otherwise the notebook name (None for loose files).
    pub notebook: Option<String>,
    pub section: Option<String>,
    pub parent_path: Option<String>,
    pub created: String,
    pub updated: String,
    pub tags: Vec<String>,
    pub color: Option<String>,
    pub pinned: bool,
    pub readonly: bool,
    pub preview: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub snippet: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PageFull {
    #[serde(flatten)]
    pub summary: PageSummary,
    pub body: String,
    /// Hash of the file on disk when it was read. Send it back on save to detect conflicts.
    pub hash: String,
    pub source_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct NewPage {
    pub title: String,
    pub notebook: Option<String>,
    pub section: Option<String>,
    /// Make it a subpage of this page.
    pub parent_id: Option<String>,
    pub body: String,
    pub tags: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct SaveRequest {
    pub id: String,
    pub body: String,
    pub title: Option<String>,
    pub tags: Option<Vec<String>>,
    pub color: Option<String>,
    pub pinned: Option<bool>,
    /// The hash the editor loaded. If the disk changed since, we never overwrite.
    pub base_hash: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveOutcome {
    pub page: PageFull,
    /// Set when the file changed on disk after the editor loaded it. Our text went here
    /// (a conflict copy next to the original) and the original was left alone.
    pub conflict_copy: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PageNode {
    pub id: String,
    pub title: String,
    pub kind: Kind,
    pub path: String,
    pub children: Vec<PageNode>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SectionNode {
    pub name: String,
    pub pages: Vec<PageNode>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct NotebookNode {
    pub name: String,
    pub linked: bool,
    pub pages: Vec<PageNode>,
    pub sections: Vec<SectionNode>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Tree {
    pub inbox: Vec<PageNode>,
    pub notebooks: Vec<NotebookNode>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TagCount {
    pub tag: String,
    pub count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SavedSearch {
    pub id: String,
    pub name: String,
    pub query: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TrashEntry {
    pub trash_id: String,
    pub original_path: String,
    pub title: String,
    pub deleted_at: String,
    /// Path inside .trash/
    pub stored_path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ConflictInfo {
    pub path: String,
    pub original: Option<String>,
    pub pattern: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LinkedFolder {
    pub name: String,
    pub path: String,
}

/// Machine-local window state of one sticky. Never stored in the synced vault.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct StickyWindow {
    pub id: String,
    pub x: Option<f64>,
    pub y: Option<f64>,
    pub width: f64,
    pub height: f64,
    pub open: bool,
    pub on_top: bool,
    pub collapsed: bool,
    pub opacity: f64,
}

impl StickyWindow {
    pub fn new(id: &str) -> Self {
        StickyWindow {
            id: id.into(),
            x: None,
            y: None,
            width: 280.0,
            height: 260.0,
            open: true,
            on_top: true,
            collapsed: false,
            opacity: 1.0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ImportReport {
    pub source: String,
    pub pages_imported: usize,
    pub files_copied: usize,
    pub skipped: usize,
    pub wikilinks: usize,
    pub embeds: usize,
    pub tags: usize,
    pub warnings: Vec<String>,
    pub report_path: Option<String>,
}
