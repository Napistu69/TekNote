//! The vault: a normal folder of Markdown files. This is the source of truth.
//!
//! Layout (synced):  Inbox/  Notebooks/<Notebook>/<Section>/<Page>.md (+ <Page>/ for subpages)
//!                   attachments/  .trash/  .tekvault/{vault.json, searches.json, tags.json}
//! Machine-local (never synced): <local>/vaults/<vault-id>/{index.sqlite, stickies.json}
use crate::conflict;
use crate::frontmatter::{self, Document};
use crate::index::{Index, IndexedPage};
use crate::markdown;
use crate::model::*;
use crate::query;
use crate::util::{self, atomic_write, from_rel, hash_bytes, now_iso, rel_string, sanitize_file_name, unique_path};
use serde::{Deserialize, Serialize};
use serde_yaml::{Mapping, Value};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

pub const FORMAT_VERSION: u32 = 1;
pub const DEFAULT_TRASH_DAYS: i64 = 30;
pub const META_DIR: &str = ".tekvault";
pub const TRASH_DIR: &str = ".trash";

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("file error: {0}")]
    Io(#[from] std::io::Error),
    #[error("index error: {0}")]
    Sql(#[from] rusqlite::Error),
    #[error("data error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("not found: {0}")]
    NotFound(String),
    #[error("{0}")]
    Invalid(String),
    #[error("read-only: {0}")]
    ReadOnly(String),
}

impl Serialize for Error {
    fn serialize<S: serde::Serializer>(&self, s: S) -> std::result::Result<S::Ok, S::Error> {
        s.serialize_str(&self.to_string())
    }
}

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VaultMeta {
    pub format_version: u32,
    pub vault_id: String,
    pub name: String,
    pub created: String,
    #[serde(default)]
    pub linked_folders: Vec<LinkedFolder>,
    #[serde(flatten)]
    pub extra: serde_json::Map<String, serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct SyncStats {
    pub changed: Vec<String>,
    pub removed: Vec<String>,
    pub conflicts: usize,
    pub total: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum ListScope {
    All,
    Inbox,
    Notebook { name: String },
    Section { notebook: String, section: String },
    Tag { tag: String },
    Pinned,
    Recent,
    Stickies,
}

pub struct Vault {
    pub root: PathBuf,
    pub local_dir: PathBuf,
    pub meta: VaultMeta,
    pub index: Index,
    pub device: String,
    /// True when the index was missing or outdated and was rebuilt on open.
    pub rebuilt_on_open: bool,
}

pub fn is_vault(root: &Path) -> bool {
    root.join(META_DIR).join("vault.json").is_file()
}

impl Vault {
    /// Create the folder layout if needed, then open. Safe to call on an existing vault.
    pub fn create(root: &Path, local_base: &Path) -> Result<Vault> {
        fs::create_dir_all(root)?;
        for d in ["Inbox", "Notebooks", "attachments", TRASH_DIR, META_DIR] {
            fs::create_dir_all(root.join(d))?;
        }
        let meta_path = root.join(META_DIR).join("vault.json");
        if !meta_path.exists() {
            let name = root.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "Vault".into());
            let meta = VaultMeta {
                format_version: FORMAT_VERSION,
                vault_id: util::new_id(),
                name,
                created: now_iso(),
                linked_folders: vec![],
                extra: Default::default(),
            };
            atomic_write(&meta_path, serde_json::to_string_pretty(&meta)?.as_bytes())?;
        }
        for (f, empty) in [("searches.json", "[]"), ("tags.json", "{}")] {
            let p = root.join(META_DIR).join(f);
            if !p.exists() {
                atomic_write(&p, empty.as_bytes())?;
            }
        }
        Self::open(root, local_base)
    }

    pub fn open(root: &Path, local_base: &Path) -> Result<Vault> {
        let meta_path = root.join(META_DIR).join("vault.json");
        if !meta_path.is_file() {
            return Err(Error::NotFound(format!("no TekNote vault at {}", root.display())));
        }
        let meta: VaultMeta = serde_json::from_slice(&fs::read(&meta_path)?)?;
        if meta.format_version > FORMAT_VERSION {
            return Err(Error::Invalid(format!("vault format {} is newer than this app ({FORMAT_VERSION})", meta.format_version)));
        }
        let local_dir = local_base.join("vaults").join(sanitize_file_name(&meta.vault_id));
        fs::create_dir_all(&local_dir)?;
        let (index, rebuilt) = Index::open(&local_dir.join("index.sqlite"))?;
        let mut v = Vault {
            root: root.to_path_buf(),
            local_dir,
            meta,
            index,
            device: util::device_name(),
            rebuilt_on_open: rebuilt,
        };
        for d in ["Inbox", "Notebooks", TRASH_DIR] {
            fs::create_dir_all(v.root.join(d))?;
        }
        let _ = v.purge_trash(DEFAULT_TRASH_DAYS);
        v.sync_index()?;
        Ok(v)
    }

    pub fn index_path(&self) -> PathBuf {
        self.local_dir.join("index.sqlite")
    }

    fn save_meta(&self) -> Result<()> {
        atomic_write(&self.root.join(META_DIR).join("vault.json"), serde_json::to_string_pretty(&self.meta)?.as_bytes())?;
        Ok(())
    }

    // ---------- paths ----------

    pub fn abs_path(&self, rel: &str) -> PathBuf {
        if let Some(rest) = rel.strip_prefix('@') {
            let (name, inner) = rest.split_once('/').unwrap_or((rest, ""));
            if let Some(l) = self.meta.linked_folders.iter().find(|l| l.name == name) {
                return from_rel(Path::new(&l.path), inner);
            }
        }
        from_rel(&self.root, rel)
    }

    fn rel_of(&self, abs: &Path) -> Option<String> {
        if abs.starts_with(&self.root) {
            return Some(rel_string(&self.root, abs));
        }
        for l in &self.meta.linked_folders {
            let lp = Path::new(&l.path);
            if abs.starts_with(lp) {
                return Some(format!("@{}/{}", l.name, rel_string(lp, abs)));
            }
        }
        None
    }

    /// (notebook, section, parent_path) from a relative path.
    fn location(&self, rel: &str) -> (Option<String>, Option<String>, Option<String>) {
        let parts: Vec<&str> = rel.split('/').collect();
        if parts.len() < 2 {
            return (None, None, None);
        }
        let (notebook, base_len) = if let Some(name) = parts[0].strip_prefix('@') {
            (Some(name.to_string()), 1)
        } else if parts[0] == "Inbox" {
            (Some("Inbox".to_string()), 1)
        } else if parts[0] == "Notebooks" && parts.len() >= 3 {
            (Some(parts[1].to_string()), 2)
        } else {
            return (None, None, None);
        };
        let dirs = &parts[base_len..parts.len() - 1];
        let mut section_parts: Vec<&str> = Vec::new();
        let mut parent = None;
        let mut in_subpages = false;
        for (i, d) in dirs.iter().enumerate() {
            let dir_rel = parts[..base_len + i].join("/");
            let sibling_md = if dir_rel.is_empty() { format!("{d}.md") } else { format!("{dir_rel}/{d}.md") };
            if self.abs_path(&sibling_md).is_file() {
                in_subpages = true;
                parent = Some(sibling_md);
            } else if !in_subpages && notebook.as_deref() != Some("Inbox") {
                section_parts.push(d);
            }
        }
        let section = if section_parts.is_empty() { None } else { Some(section_parts.join("/")) };
        (notebook, section, parent)
    }

    fn skip_dir(name: &str) -> bool {
        name.starts_with('.') || name == "attachments" || name == "node_modules"
    }

    // ---------- indexing ----------

    /// Fast scan: stat every Markdown file, re-read only what changed (mtime/size/hash),
    /// drop what disappeared, record conflict copies.
    pub fn sync_index(&mut self) -> Result<SyncStats> {
        self.index.conn.execute_batch("BEGIN")?;
        match self.sync_index_inner() {
            Ok(s) => {
                self.index.conn.execute_batch("COMMIT")?;
                Ok(s)
            }
            Err(e) => {
                let _ = self.index.conn.execute_batch("ROLLBACK");
                Err(e)
            }
        }
    }

    fn sync_index_inner(&mut self) -> Result<SyncStats> {
        let mut stats = SyncStats::default();
        let mut seen: HashSet<String> = HashSet::new();
        let mut conflicts: Vec<ConflictInfo> = Vec::new();
        let mut roots: Vec<(PathBuf, String)> = vec![(self.root.clone(), String::new())];
        for l in &self.meta.linked_folders {
            roots.push((PathBuf::from(&l.path), format!("@{}/", l.name)));
        }
        for (base, prefix) in roots {
            if !base.is_dir() {
                continue;
            }
            let walker = walkdir::WalkDir::new(&base).follow_links(false).into_iter().filter_entry(|e| {
                e.depth() == 0 || !(e.file_type().is_dir() && Self::skip_dir(&e.file_name().to_string_lossy()))
            });
            for e in walker.filter_map(|e| e.ok()) {
                if !e.file_type().is_file() {
                    continue;
                }
                let name = e.file_name().to_string_lossy().to_string();
                if !name.to_lowercase().ends_with(".md") || util::is_temp_file(&name) || name.starts_with('.') {
                    continue;
                }
                let rel = format!("{}{}", prefix, rel_string(&base, e.path()));
                if let Some(c) = conflict::classify(&name) {
                    let orig = e.path().with_file_name(&c.original_name);
                    if !c.needs_original || orig.is_file() {
                        let orig_rel = rel.rsplit_once('/').map(|(d, _)| format!("{d}/{}", c.original_name)).unwrap_or(c.original_name.clone());
                        conflicts.push(ConflictInfo { path: rel, original: Some(orig_rel), pattern: c.pattern.into() });
                        continue;
                    }
                }
                let meta = match e.metadata() {
                    Ok(m) => m,
                    Err(_) => continue,
                };
                let (mt, sz) = (util::mtime_ms(&meta), meta.len() as i64);
                seen.insert(rel.clone());
                match self.index.file_state(&rel) {
                    Some((_, m, s, _)) if m == mt && s == sz => {}
                    _ => {
                        if self.index_file(&rel)? {
                            stats.changed.push(rel);
                        }
                    }
                }
            }
        }
        for p in self.index.all_paths() {
            if !seen.contains(&p) {
                self.index.remove_path(&p)?;
                stats.removed.push(p);
            }
        }
        stats.conflicts = conflicts.len();
        self.index.set_conflicts(&conflicts)?;
        stats.total = self.index.count() as usize;
        Ok(stats)
    }

    /// Delete the cache file and rebuild it from the Markdown files.
    pub fn rebuild_index(&mut self) -> Result<SyncStats> {
        self.index.reset()?;
        self.sync_index()
    }

    /// (Re)index one file. Returns true when the index content changed.
    pub fn index_file(&mut self, rel: &str) -> Result<bool> {
        let abs = self.abs_path(rel);
        let bytes = match fs::read(&abs) {
            Ok(b) => b,
            Err(_) => {
                self.index.remove_path(rel)?;
                return Ok(true);
            }
        };
        let meta = fs::metadata(&abs)?;
        let hash = hash_bytes(&bytes);
        let prev = self.index.file_state(rel);
        let text = String::from_utf8_lossy(&bytes);
        let doc = frontmatter::parse(&text);
        let fm = doc.fm.clone().unwrap_or_default();
        let pseudo = format!("p{}", &hash_bytes(rel.as_bytes())[..20]);
        let mut id = frontmatter::get_str(&fm, "id").filter(|s| !s.trim().is_empty()).unwrap_or_else(|| pseudo.clone());
        if let Some(other) = self.index.path_of(&id) {
            if other != rel && self.abs_path(&other).is_file() {
                id = pseudo; // duplicate id (e.g. a copied file): keep both visible
            }
        }
        let stem = abs.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
        let title = frontmatter::get_str(&fm, "title").filter(|t| !t.trim().is_empty()).unwrap_or(stem);
        let kind = Kind::parse(&frontmatter::get_str(&fm, "kind").unwrap_or_default());
        let mtime_iso = meta
            .modified()
            .ok()
            .map(|t| chrono::DateTime::<chrono::Local>::from(t).to_rfc3339_opts(chrono::SecondsFormat::Secs, false))
            .unwrap_or_else(now_iso);
        let scan = markdown::scan(&doc.body);
        let mut tags = frontmatter::get_tags(&fm);
        for t in scan.tags {
            if !tags.iter().any(|x| x.eq_ignore_ascii_case(&t)) {
                tags.push(t);
            }
        }
        let (notebook, section, parent_path) = self.location(rel);
        let summary = PageSummary {
            id: id.clone(),
            path: rel.to_string(),
            title,
            kind,
            notebook,
            section,
            parent_path,
            created: frontmatter::get_str(&fm, "created").unwrap_or_else(|| mtime_iso.clone()),
            updated: frontmatter::get_str(&fm, "updated").unwrap_or(mtime_iso),
            tags,
            color: frontmatter::get_str(&fm, "color").map(|c| c.to_lowercase()),
            pinned: frontmatter::get_bool(&fm, "pinned"),
            readonly: rel.starts_with('@'),
            preview: markdown::preview(&doc.body),
            snippet: None,
        };
        let page = IndexedPage {
            summary,
            mtime: util::mtime_ms(&meta),
            size: meta.len() as i64,
            hash: hash.clone(),
            body: doc.body,
            links: scan.links,
            has_attachment: scan.has_attachment,
            source: frontmatter::get_str(&fm, "source_url").or_else(|| frontmatter::get_str(&fm, "source_app")),
            import_key: frontmatter::get_str(&fm, "import_key"),
        };
        self.index.upsert(&page)?;
        Ok(prev.map(|(pid, _, _, h)| h != hash || pid != id).unwrap_or(true))
    }

    fn reindex_if_stale(&mut self, rel: &str) -> Result<()> {
        let abs = self.abs_path(rel);
        if let Ok(m) = fs::metadata(&abs) {
            match self.index.file_state(rel) {
                Some((_, mt, sz, _)) if mt == util::mtime_ms(&m) && sz == m.len() as i64 => {}
                _ => {
                    self.index_file(rel)?;
                }
            }
        }
        Ok(())
    }

    fn rel_for_id(&self, id: &str) -> Result<String> {
        self.index.path_of(id).ok_or_else(|| Error::NotFound(format!("page {id}")))
    }

    // ---------- reading ----------

    pub fn read_page(&mut self, id: &str) -> Result<PageFull> {
        let rel = self.rel_for_id(id)?;
        self.reindex_if_stale(&rel)?;
        let rel = self.rel_for_id(id).or_else(|_| Ok::<_, Error>(rel))?;
        let bytes = fs::read(self.abs_path(&rel))?;
        let text = String::from_utf8_lossy(&bytes);
        let doc = frontmatter::parse(&text);
        let summary = self.index.get(id).ok_or_else(|| Error::NotFound(format!("page {id}")))?;
        let fm = doc.fm.unwrap_or_default();
        Ok(PageFull {
            summary,
            body: doc.body,
            hash: hash_bytes(&bytes),
            source_url: frontmatter::get_str(&fm, "source_url"),
        })
    }

    pub fn list(&self, scope: &ListScope) -> Vec<PageSummary> {
        let ix = &self.index;
        match scope {
            ListScope::All => ix.list_where("1=1", &[], "p.updated DESC"),
            ListScope::Inbox => ix.list_where("p.notebook = 'Inbox'", &[], "p.updated DESC"),
            ListScope::Notebook { name } => ix.list_where("p.notebook = ?1", &[name], "p.section, lower(p.title)"),
            ListScope::Section { notebook, section } => {
                ix.list_where("p.notebook = ?1 AND p.section = ?2", &[notebook, section], "lower(p.title)")
            }
            ListScope::Tag { tag } => ix.list_where(
                "EXISTS(SELECT 1 FROM tags t WHERE t.page_id = p.id AND (t.tag = ?1 COLLATE NOCASE OR lower(t.tag) LIKE lower(?1) || '/%'))",
                &[tag],
                "p.updated DESC",
            ),
            ListScope::Pinned => ix.list_where("p.pinned = 1", &[], "lower(p.title)"),
            ListScope::Recent => ix.list_where("1=1", &[], "p.updated DESC LIMIT 50"),
            ListScope::Stickies => ix.list_where("p.kind = 'sticky'", &[], "p.updated DESC"),
        }
    }

    pub fn search(&self, q: &str, limit: usize) -> Result<Vec<PageSummary>> {
        let parsed = query::parse(q);
        Ok(self.index.search(&parsed, limit)?)
    }

    pub fn tags(&self) -> Vec<TagCount> {
        self.index.tag_counts()
    }

    pub fn conflicts(&self) -> Vec<ConflictInfo> {
        self.index.conflicts()
    }

    /// Resolve a [[wikilink]] target to a page id: by title, then by file name.
    pub fn resolve_link(&self, target: &str) -> Option<String> {
        let t = target.trim().trim_end_matches(".md");
        let name = t.rsplit('/').next().unwrap_or(t);
        self.index
            .conn
            .query_row(
                "SELECT id FROM pages WHERE title = ?1 COLLATE NOCASE OR path = ?2 OR path LIKE ?3 ORDER BY (title = ?1 COLLATE NOCASE) DESC LIMIT 1",
                rusqlite::params![t, format!("{t}.md"), format!("%/{name}.md")],
                |r| r.get(0),
            )
            .ok()
    }

    pub fn tree(&self) -> Tree {
        let all = self.index.list_where("1=1", &[], "lower(p.title)");
        let mut nb_names: BTreeSet<String> = BTreeSet::new();
        let mut sections: HashMap<String, BTreeSet<String>> = HashMap::new();
        if let Ok(rd) = fs::read_dir(self.root.join("Notebooks")) {
            for e in rd.flatten() {
                if e.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                    let name = e.file_name().to_string_lossy().to_string();
                    if Self::skip_dir(&name) {
                        continue;
                    }
                    let set = sections.entry(name.clone()).or_default();
                    if let Ok(rd2) = fs::read_dir(e.path()) {
                        for s in rd2.flatten() {
                            let sname = s.file_name().to_string_lossy().to_string();
                            if s.file_type().map(|t| t.is_dir()).unwrap_or(false)
                                && !Self::skip_dir(&sname)
                                && !e.path().join(format!("{sname}.md")).is_file()
                            {
                                set.insert(sname);
                            }
                        }
                    }
                    nb_names.insert(name);
                }
            }
        }
        for p in &all {
            if let Some(nb) = &p.notebook {
                if nb != "Inbox" && !p.readonly {
                    nb_names.insert(nb.clone());
                    if let Some(s) = &p.section {
                        sections.entry(nb.clone()).or_default().insert(s.clone());
                    }
                }
            }
        }
        let nest = |items: Vec<&PageSummary>| -> Vec<PageNode> {
            let paths: HashSet<&str> = items.iter().map(|p| p.path.as_str()).collect();
            fn build(parent: Option<&str>, items: &[&PageSummary], paths: &HashSet<&str>) -> Vec<PageNode> {
                items
                    .iter()
                    .filter(|p| match (parent, p.parent_path.as_deref()) {
                        (None, None) => true,
                        (None, Some(pp)) => !paths.contains(pp),
                        (Some(a), Some(b)) => a == b,
                        (Some(_), None) => false,
                    })
                    .map(|p| PageNode {
                        id: p.id.clone(),
                        title: p.title.clone(),
                        kind: p.kind,
                        path: p.path.clone(),
                        children: build(Some(&p.path), items, paths),
                    })
                    .collect()
            }
            build(None, &items, &paths)
        };
        let inbox = nest(all.iter().filter(|p| p.notebook.as_deref() == Some("Inbox")).collect());
        let mut notebooks = Vec::new();
        for nb in nb_names {
            let in_nb: Vec<&PageSummary> = all.iter().filter(|p| p.notebook.as_deref() == Some(nb.as_str()) && !p.readonly).collect();
            let secs = sections.remove(&nb).unwrap_or_default();
            notebooks.push(NotebookNode {
                pages: nest(in_nb.iter().copied().filter(|p| p.section.is_none()).collect()),
                sections: secs
                    .into_iter()
                    .map(|s| SectionNode {
                        pages: nest(in_nb.iter().copied().filter(|p| p.section.as_deref() == Some(s.as_str())).collect()),
                        name: s,
                    })
                    .collect(),
                name: nb,
                linked: false,
            });
        }
        for l in &self.meta.linked_folders {
            let prefix = format!("@{}/", l.name);
            let in_l: Vec<&PageSummary> = all.iter().filter(|p| p.path.starts_with(&prefix)).collect();
            let secs: BTreeSet<String> = in_l.iter().filter_map(|p| p.section.clone()).collect();
            notebooks.push(NotebookNode {
                pages: nest(in_l.iter().copied().filter(|p| p.section.is_none()).collect()),
                sections: secs
                    .into_iter()
                    .map(|s| SectionNode {
                        pages: nest(in_l.iter().copied().filter(|p| p.section.as_deref() == Some(s.as_str())).collect()),
                        name: s,
                    })
                    .collect(),
                name: l.name.clone(),
                linked: true,
            });
        }
        Tree { inbox, notebooks }
    }

    // ---------- writing ----------

    pub fn create_notebook(&self, name: &str) -> Result<String> {
        let n = sanitize_file_name(name);
        fs::create_dir_all(self.root.join("Notebooks").join(&n))?;
        Ok(n)
    }

    pub fn create_section(&self, notebook: &str, name: &str) -> Result<String> {
        let n = sanitize_file_name(name);
        fs::create_dir_all(self.root.join("Notebooks").join(sanitize_file_name(notebook)).join(&n))?;
        Ok(n)
    }

    fn base_fm(id: &str, title: &str, kind: Kind, tags: &[String]) -> Mapping {
        let now = now_iso();
        let mut fm = Mapping::new();
        frontmatter::set_str(&mut fm, "id", id);
        frontmatter::set_str(&mut fm, "title", title);
        frontmatter::set_str(&mut fm, "kind", kind.as_str());
        frontmatter::set_str(&mut fm, "created", &now);
        frontmatter::set_str(&mut fm, "updated", &now);
        frontmatter::set_tags(&mut fm, tags);
        fm
    }

    pub fn create_page(&mut self, np: &NewPage) -> Result<PageFull> {
        let title = if np.title.trim().is_empty() { "Untitled".to_string() } else { np.title.trim().to_string() };
        let dir = if let Some(pid) = &np.parent_id {
            let prel = self.rel_for_id(pid)?;
            if prel.starts_with('@') {
                return Err(Error::ReadOnly("linked folders are read-only in v0.1".into()));
            }
            let p = self.abs_path(&prel);
            p.with_extension("")
        } else if let Some(nb) = np.notebook.as_deref().filter(|s| !s.is_empty() && *s != "Inbox") {
            let mut d = self.root.join("Notebooks").join(sanitize_file_name(nb));
            if let Some(s) = np.section.as_deref().filter(|s| !s.is_empty()) {
                for part in s.split('/') {
                    d = d.join(sanitize_file_name(part));
                }
            }
            d
        } else {
            self.root.join("Inbox")
        };
        fs::create_dir_all(&dir)?;
        let path = unique_path(&dir, &sanitize_file_name(&title), ".md");
        let id = util::new_id();
        let fm = Self::base_fm(&id, &title, Kind::Page, &np.tags);
        atomic_write(&path, frontmatter::render(&fm, &np.body, None).as_bytes())?;
        let rel = rel_string(&self.root, &path);
        self.index_file(&rel)?;
        self.read_page(&id)
    }

    pub fn save_page(&mut self, req: &SaveRequest) -> Result<SaveOutcome> {
        let rel = self.rel_for_id(&req.id)?;
        if rel.starts_with('@') {
            return Err(Error::ReadOnly("linked folders are read-only in v0.1".into()));
        }
        let abs = self.abs_path(&rel);
        let current = fs::read(&abs)?;
        let cur_hash = hash_bytes(&current);
        let text = String::from_utf8_lossy(&current).to_string();
        let doc = frontmatter::parse(&text);
        let mut fm = doc.fm.clone().unwrap_or_default();

        if let Some(base) = &req.base_hash {
            if *base != cur_hash {
                // The file changed on disk after the editor loaded it. Never overwrite it.
                frontmatter::set_str(&mut fm, "updated", &now_iso());
                let stem = abs.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                let name = conflict::conflict_copy_name(&stem, &self.device, &chrono::Local::now());
                let cpath = unique_path(abs.parent().unwrap(), name.trim_end_matches(".md"), ".md");
                atomic_write(&cpath, frontmatter::render(&fm, &req.body, None).as_bytes())?;
                self.sync_index()?;
                let page = self.read_page(&req.id)?;
                return Ok(SaveOutcome { page, conflict_copy: Some(rel_string(&self.root, &cpath)) });
            }
        }

        let mut id = req.id.clone();
        if frontmatter::get_str(&fm, "id").map(|s| s != id).unwrap_or(true) {
            // File had no id (imported or hand-made): give it a permanent one now.
            id = util::new_id();
            let mut ordered = Mapping::new();
            frontmatter::set_str(&mut ordered, "id", &id);
            for (k, v) in fm.iter() {
                if k.as_str() != Some("id") {
                    ordered.insert(k.clone(), v.clone());
                }
            }
            fm = ordered;
        }
        let old_title = frontmatter::get_str(&fm, "title");
        let kind = Kind::parse(&frontmatter::get_str(&fm, "kind").unwrap_or_default());
        let new_title = match (&req.title, kind) {
            (Some(t), _) if !t.trim().is_empty() => Some(t.trim().to_string()),
            (None, Kind::Sticky) => markdown::derive_title(&req.body).or(Some("Sticky note".into())),
            _ => None,
        };
        if let Some(t) = &new_title {
            frontmatter::set_str(&mut fm, "title", t);
        } else if old_title.is_none() {
            let stem = abs.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
            frontmatter::set_str(&mut fm, "title", &stem);
        }
        if frontmatter::get_str(&fm, "kind").is_none() {
            frontmatter::set_str(&mut fm, "kind", "page");
        }
        if frontmatter::get_str(&fm, "created").is_none() {
            frontmatter::set_str(&mut fm, "created", &now_iso());
        }
        if let Some(tags) = &req.tags {
            frontmatter::set_tags(&mut fm, tags);
        }
        if let Some(c) = &req.color {
            frontmatter::set_str(&mut fm, "color", &c.to_lowercase());
        }
        if let Some(p) = req.pinned {
            frontmatter::set(&mut fm, "pinned", Value::Bool(p));
        }
        let unchanged = doc.fm.as_ref().map(|old| {
            let mut a = old.clone();
            let mut b = fm.clone();
            a.remove("updated");
            b.remove("updated");
            a == b
        }) == Some(true)
            && doc.body == req.body;
        if unchanged {
            let page = self.read_page(&req.id)?;
            return Ok(SaveOutcome { page, conflict_copy: None });
        }
        frontmatter::set_str(&mut fm, "updated", &now_iso());
        let out = frontmatter::render(&fm, &req.body, Some(&doc));

        // Rename the file when a page's title changes (stickies keep their file name).
        let mut target = abs.clone();
        if kind != Kind::Sticky {
            if let (Some(t), Some(stem)) = (&new_title, abs.file_stem().map(|s| s.to_string_lossy().to_string())) {
                let wanted = sanitize_file_name(t);
                if wanted != stem && old_title.as_deref() != Some(t.as_str()) {
                    target = unique_path(abs.parent().unwrap(), &wanted, ".md");
                }
            }
        }
        atomic_write(&target, out.as_bytes())?;
        if target != abs {
            let old_dir = abs.with_extension("");
            if old_dir.is_dir() {
                util::move_path(&old_dir, &target.with_extension(""))?;
            }
            fs::remove_file(&abs)?;
            self.index.remove_path(&rel)?;
            self.sync_index()?;
        } else {
            self.index_file(&rel)?;
        }
        let page = self.read_page(&id)?;
        Ok(SaveOutcome { page, conflict_copy: None })
    }

    /// Save an attachment next to the page and return the relative Markdown link target.
    pub fn save_attachment(&mut self, page_id: &str, file_name: &str, bytes: &[u8]) -> Result<String> {
        let rel = self.rel_for_id(page_id)?;
        let abs = self.abs_path(&rel);
        let (dir, prefix) = if rel.starts_with("Inbox/") || !rel.contains('/') {
            (self.root.join("attachments"), if rel.contains('/') { "../attachments" } else { "attachments" })
        } else {
            (abs.parent().unwrap().join("attachments"), "attachments")
        };
        let clean = sanitize_file_name(file_name).replace(' ', "-");
        let name = format!("{}-{}", &hash_bytes(bytes)[..8], clean);
        atomic_write(&dir.join(&name), bytes)?;
        Ok(format!("{prefix}/{name}"))
    }

    // ---------- trash (30 days, never a permanent delete on click) ----------

    fn trash_manifest_path(&self) -> PathBuf {
        self.root.join(TRASH_DIR).join("trash.json")
    }

    pub fn list_trash(&self) -> Vec<TrashEntry> {
        fs::read(self.trash_manifest_path()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }

    fn write_trash(&self, list: &[TrashEntry]) -> Result<()> {
        atomic_write(&self.trash_manifest_path(), serde_json::to_string_pretty(list)?.as_bytes())?;
        Ok(())
    }

    pub fn trash_page(&mut self, id: &str) -> Result<TrashEntry> {
        let rel = self.rel_for_id(id)?;
        if rel.starts_with('@') {
            return Err(Error::ReadOnly("linked folders are read-only in v0.1".into()));
        }
        let title = self.index.get(id).map(|s| s.title).unwrap_or_default();
        let abs = self.abs_path(&rel);
        let tid = format!("{}-{}", chrono::Local::now().format("%Y%m%d%H%M%S"), util::rand_suffix());
        let dest_dir = self.root.join(TRASH_DIR).join(&tid);
        let fname = abs.file_name().unwrap().to_owned();
        util::move_path(&abs, &dest_dir.join(&fname))?;
        let sub = abs.with_extension("");
        if sub.is_dir() {
            util::move_path(&sub, &dest_dir.join(sub.file_name().unwrap()))?;
        }
        let entry = TrashEntry {
            trash_id: tid.clone(),
            original_path: rel.clone(),
            title,
            deleted_at: now_iso(),
            stored_path: format!("{TRASH_DIR}/{tid}/{}", fname.to_string_lossy()),
        };
        let mut list = self.list_trash();
        list.push(entry.clone());
        self.write_trash(&list)?;
        let _ = self.remove_sticky_window(id);
        self.sync_index()?;
        Ok(entry)
    }

    pub fn restore_trash(&mut self, trash_id: &str) -> Result<String> {
        let mut list = self.list_trash();
        let pos = list.iter().position(|e| e.trash_id == trash_id).ok_or_else(|| Error::NotFound(trash_id.into()))?;
        let e = list.remove(pos);
        let src = from_rel(&self.root, &e.stored_path);
        let orig = from_rel(&self.root, &e.original_path);
        let stem = orig.file_stem().unwrap().to_string_lossy().to_string();
        let dest = unique_path(orig.parent().unwrap(), &stem, ".md");
        util::move_path(&src, &dest)?;
        let sub = src.with_extension("");
        if sub.is_dir() {
            util::move_path(&sub, &dest.with_extension(""))?;
        }
        let _ = fs::remove_dir_all(self.root.join(TRASH_DIR).join(trash_id));
        self.write_trash(&list)?;
        self.sync_index()?;
        Ok(rel_string(&self.root, &dest))
    }

    /// Permanently remove trash entries older than days (0 = everything).
    pub fn purge_trash(&mut self, days: i64) -> Result<usize> {
        let list = self.list_trash();
        if list.is_empty() {
            return Ok(0);
        }
        let now = chrono::Local::now();
        let (gone, keep): (Vec<_>, Vec<_>) = list.into_iter().partition(|e| {
            chrono::DateTime::parse_from_rfc3339(&e.deleted_at)
                .map(|d| (now.signed_duration_since(d)).num_days() >= days)
                .unwrap_or(false)
        });
        for e in &gone {
            let _ = fs::remove_dir_all(self.root.join(TRASH_DIR).join(&e.trash_id));
        }
        if !gone.is_empty() {
            self.write_trash(&keep)?;
        }
        Ok(gone.len())
    }

    // ---------- saved searches ----------

    fn searches_path(&self) -> PathBuf {
        self.root.join(META_DIR).join("searches.json")
    }

    pub fn saved_searches(&self) -> Vec<SavedSearch> {
        fs::read(self.searches_path()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }

    pub fn save_search(&self, name: &str, q: &str) -> Result<SavedSearch> {
        let mut list = self.saved_searches();
        let s = SavedSearch { id: util::new_id(), name: name.trim().to_string(), query: q.trim().to_string() };
        list.push(s.clone());
        atomic_write(&self.searches_path(), serde_json::to_string_pretty(&list)?.as_bytes())?;
        Ok(s)
    }

    pub fn delete_search(&self, id: &str) -> Result<()> {
        let list: Vec<SavedSearch> = self.saved_searches().into_iter().filter(|s| s.id != id).collect();
        atomic_write(&self.searches_path(), serde_json::to_string_pretty(&list)?.as_bytes())?;
        Ok(())
    }

    // ---------- stickies ----------

    fn sticky_state_path(&self) -> PathBuf {
        self.local_dir.join("stickies.json")
    }

    fn read_sticky_state(&self) -> Vec<StickyWindow> {
        fs::read(self.sticky_state_path()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }

    fn write_sticky_state(&self, list: &[StickyWindow]) -> Result<()> {
        atomic_write(&self.sticky_state_path(), serde_json::to_string_pretty(list)?.as_bytes())?;
        Ok(())
    }

    /// Window state for every sticky that still exists in the vault.
    pub fn sticky_windows(&self) -> Vec<StickyWindow> {
        let stickies: HashSet<String> = self.list(&ListScope::Stickies).into_iter().map(|s| s.id).collect();
        let mut out: Vec<StickyWindow> = self.read_sticky_state().into_iter().filter(|w| stickies.contains(&w.id)).collect();
        for id in stickies {
            if !out.iter().any(|w| w.id == id) {
                let mut w = StickyWindow::new(&id);
                w.open = false;
                out.push(w);
            }
        }
        out
    }

    pub fn set_sticky_window(&self, w: &StickyWindow) -> Result<()> {
        let mut list = self.read_sticky_state();
        list.retain(|x| x.id != w.id);
        list.push(w.clone());
        self.write_sticky_state(&list)
    }

    fn remove_sticky_window(&self, id: &str) -> Result<()> {
        let mut list = self.read_sticky_state();
        list.retain(|x| x.id != id);
        self.write_sticky_state(&list)
    }

    pub fn create_sticky(&mut self, color: Option<&str>, body: &str) -> Result<PageFull> {
        let color = color
            .map(|c| c.to_lowercase())
            .filter(|c| STICKY_COLORS.contains(&c.as_str()))
            .unwrap_or_else(|| "yellow".into());
        let dir = self.root.join("Inbox");
        let stem = format!("{} sticky", chrono::Local::now().format("%Y-%m-%d %H%M"));
        let path = unique_path(&dir, &stem, ".md");
        let id = util::new_id();
        let title = markdown::derive_title(body).unwrap_or_else(|| "Sticky note".into());
        let mut fm = Self::base_fm(&id, &title, Kind::Sticky, &[]);
        frontmatter::set_str(&mut fm, "color", &color);
        frontmatter::set(&mut fm, "pinned", Value::Bool(false));
        atomic_write(&path, frontmatter::render(&fm, body, None).as_bytes())?;
        let rel = rel_string(&self.root, &path);
        self.index_file(&rel)?;
        self.set_sticky_window(&StickyWindow::new(&id))?;
        self.read_page(&id)
    }

    fn move_with_kind(&mut self, id: &str, dir: PathBuf, kind: Kind, color: Option<&str>) -> Result<PageFull> {
        let rel = self.rel_for_id(id)?;
        if rel.starts_with('@') {
            return Err(Error::ReadOnly("linked folders are read-only in v0.1".into()));
        }
        let abs = self.abs_path(&rel);
        let text = fs::read_to_string(&abs)?;
        let doc: Document = frontmatter::parse(&text);
        let mut fm = doc.fm.clone().unwrap_or_default();
        let title = frontmatter::get_str(&fm, "title").unwrap_or_else(|| "Untitled".into());
        frontmatter::set_str(&mut fm, "kind", kind.as_str());
        frontmatter::set_str(&mut fm, "updated", &now_iso());
        if let Some(c) = color {
            if frontmatter::get_str(&fm, "color").is_none() {
                frontmatter::set_str(&mut fm, "color", c);
            }
        }
        fs::create_dir_all(&dir)?;
        let stem = if kind == Kind::Sticky {
            format!("{} sticky", chrono::Local::now().format("%Y-%m-%d %H%M"))
        } else {
            sanitize_file_name(&title)
        };
        let target = unique_path(&dir, &stem, ".md");
        atomic_write(&target, frontmatter::render(&fm, &doc.body, None).as_bytes())?;
        fs::remove_file(&abs)?;
        self.sync_index()?;
        self.read_page(id)
    }

    /// File a sticky into a notebook/section as a full page.
    pub fn promote_sticky(&mut self, id: &str, notebook: &str, section: Option<&str>) -> Result<PageFull> {
        let mut dir = self.root.join("Notebooks").join(sanitize_file_name(notebook));
        if let Some(s) = section.filter(|s| !s.is_empty()) {
            dir = dir.join(sanitize_file_name(s));
        }
        let p = self.move_with_kind(id, dir, Kind::Page, None)?;
        self.remove_sticky_window(id)?;
        Ok(p)
    }

    /// The reverse: turn a page back into a sticky in the Inbox.
    pub fn demote_to_sticky(&mut self, id: &str) -> Result<PageFull> {
        let dir = self.root.join("Inbox");
        let p = self.move_with_kind(id, dir, Kind::Sticky, Some("yellow"))?;
        self.set_sticky_window(&StickyWindow::new(id))?;
        Ok(p)
    }

    // ---------- linked folders (index in place, read-only) ----------

    pub fn link_folder(&mut self, src: &Path, name: Option<&str>) -> Result<LinkedFolder> {
        let src = fs::canonicalize(src)?;
        if src.starts_with(fs::canonicalize(&self.root)?) {
            return Err(Error::Invalid("that folder is already inside the vault".into()));
        }
        let base = name
            .map(sanitize_file_name)
            .unwrap_or_else(|| sanitize_file_name(&src.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()));
        let mut n = base.clone();
        let mut i = 2;
        while self.meta.linked_folders.iter().any(|l| l.name == n) {
            n = format!("{base} {i}");
            i += 1;
        }
        let lf = LinkedFolder { name: n, path: src.to_string_lossy().to_string() };
        self.meta.linked_folders.push(lf.clone());
        self.save_meta()?;
        self.sync_index()?;
        Ok(lf)
    }

    pub fn rel_from_abs(&self, abs: &Path) -> Option<String> {
        self.rel_of(abs)
    }
}
