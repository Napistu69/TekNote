//! Plain Markdown / Obsidian folder importer. Strictly read-only on the source folder.
use crate::frontmatter;
use crate::markdown;
use crate::model::ImportReport;
use crate::util::{self, atomic_write, rel_string, unique_path};
use crate::vault::{Result, Vault};
use serde::{Deserialize, Serialize};
use serde_yaml::Mapping;
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MdImportMode {
    /// Copy files into the vault (the source is never touched).
    Copy,
    /// Index the folder where it is, read-only (nothing is copied or written).
    Link,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MdLayout {
    /// Brief 5.4: first-level folders become Notebooks, second-level Sections, loose files go to Inbox.
    FirstLevelNotebooks,
    /// The whole source becomes one Notebook (keeps every relative link working as-is).
    SourceAsNotebook,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MdImportOptions {
    pub mode: MdImportMode,
    pub layout: MdLayout,
    /// Add a permanent "id" to copied pages that have none. Off by default: pages get an id
    /// the first time you save them in TekNote.
    pub assign_ids: bool,
}

impl Default for MdImportOptions {
    fn default() -> Self {
        MdImportOptions { mode: MdImportMode::Copy, layout: MdLayout::FirstLevelNotebooks, assign_ids: false }
    }
}

fn hidden(name: &str) -> bool {
    name.starts_with('.')
}

pub fn import_markdown_folder(v: &mut Vault, src: &Path, opts: &MdImportOptions) -> Result<ImportReport> {
    if !src.is_dir() {
        return Err(crate::vault::Error::NotFound(format!("folder {}", src.display())));
    }
    let src_name = util::sanitize_file_name(&src.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "Imported".into()));
    let mut rep = ImportReport { source: src.display().to_string(), ..Default::default() };

    let walker = walkdir::WalkDir::new(src)
        .follow_links(false)
        .into_iter()
        .filter_entry(|e| e.depth() == 0 || !hidden(&e.file_name().to_string_lossy()));
    let files: Vec<_> = walker.filter_map(|e| e.ok()).filter(|e| e.file_type().is_file()).collect();

    // Count links/tags (read only).
    for e in &files {
        if e.file_name().to_string_lossy().to_lowercase().ends_with(".md") {
            if let Ok(t) = fs::read_to_string(e.path()) {
                let doc = frontmatter::parse(&t);
                let s = markdown::scan(&doc.body);
                rep.wikilinks += s.links.iter().filter(|l| !l.1).count();
                rep.embeds += s.links.iter().filter(|l| l.1).count();
                rep.tags += s.tags.len() + doc.fm.as_ref().map(|f| frontmatter::get_tags(f).len()).unwrap_or(0);
            } else {
                rep.warnings.push(format!("not UTF-8 text, skipped: {}", rel_string(src, e.path())));
                rep.skipped += 1;
            }
        }
    }

    match opts.mode {
        MdImportMode::Link => {
            let lf = v.link_folder(src, None)?;
            rep.pages_imported = v.list(&crate::vault::ListScope::All).iter().filter(|p| p.path.starts_with(&format!("@{}/", lf.name))).count();
            rep.warnings.push(format!("indexed in place as \"{}\" (read-only in v0.1)", lf.name));
        }
        MdImportMode::Copy => {
            for e in &files {
                let rel = rel_string(src, e.path());
                let parts: Vec<&str> = rel.split('/').collect();
                let is_md = rel.to_lowercase().ends_with(".md");
                let dest = match opts.layout {
                    MdLayout::SourceAsNotebook => util::from_rel(&v.root.join("Notebooks").join(&src_name), &rel),
                    MdLayout::FirstLevelNotebooks => {
                        if parts.len() > 1 {
                            util::from_rel(&v.root.join("Notebooks"), &rel)
                        } else if is_md {
                            v.root.join("Inbox").join(parts[0])
                        } else {
                            v.root.join("attachments").join(parts[0])
                        }
                    }
                };
                let dest = if dest.exists() {
                    if !is_md && fs::read(&dest).ok() == fs::read(e.path()).ok() {
                        continue; // identical attachment already there
                    }
                    let stem = dest.file_stem().unwrap().to_string_lossy().to_string();
                    let ext = dest.extension().map(|x| format!(".{}", x.to_string_lossy())).unwrap_or_default();
                    unique_path(dest.parent().unwrap(), &stem, &ext)
                } else {
                    dest
                };
                if let Some(p) = dest.parent() {
                    fs::create_dir_all(p)?;
                }
                if is_md {
                    let bytes = fs::read(e.path())?;
                    let out = match (opts.assign_ids, std::str::from_utf8(&bytes)) {
                        (true, Ok(text)) => {
                            let doc = frontmatter::parse(text);
                            if doc.fm.as_ref().and_then(|f| frontmatter::get_str(f, "id")).is_some() {
                                bytes.clone()
                            } else {
                                let mut fm = Mapping::new();
                                frontmatter::set_str(&mut fm, "id", &util::new_id());
                                if let Some(old) = &doc.fm {
                                    for (k, val) in old {
                                        fm.insert(k.clone(), val.clone());
                                    }
                                }
                                frontmatter::render(&fm, &doc.body, None).into_bytes()
                            }
                        }
                        _ => bytes.clone(),
                    };
                    atomic_write(&dest, &out)?;
                    rep.pages_imported += 1;
                } else {
                    fs::copy(e.path(), &dest)?;
                    rep.files_copied += 1;
                }
            }
        }
    }
    write_report(v, "Markdown folder", &mut rep)?;
    v.sync_index()?;
    Ok(rep)
}

/// Write "Inbox/Import report <date>.md" and remember its path in the report.
pub fn write_report(v: &mut Vault, what: &str, rep: &mut ImportReport) -> Result<()> {
    let now = chrono::Local::now();
    let stem = format!("Import report {}", now.format("%Y-%m-%d %H%M%S"));
    let path = unique_path(&v.root.join("Inbox"), &stem, ".md");
    let mut fm = Mapping::new();
    frontmatter::set_str(&mut fm, "id", &util::new_id());
    frontmatter::set_str(&mut fm, "title", &stem);
    frontmatter::set_str(&mut fm, "kind", "page");
    frontmatter::set_str(&mut fm, "created", &util::now_iso());
    frontmatter::set_str(&mut fm, "updated", &util::now_iso());
    frontmatter::set_tags(&mut fm, &["import-report".to_string()]);
    let mut body = format!(
        "# Import report\n\n- Importer: {what}\n- Source: {}\n- Pages imported: {}\n- Other files copied: {}\n- Skipped: {}\n- Wiki links: {}\n- Embeds: {}\n- Tags seen: {}\n",
        rep.source, rep.pages_imported, rep.files_copied, rep.skipped, rep.wikilinks, rep.embeds, rep.tags
    );
    if !rep.warnings.is_empty() {
        body.push_str("\n## Notes\n\n");
        for w in &rep.warnings {
            body.push_str(&format!("- {w}\n"));
        }
    }
    body.push_str("\nThe source was only read, never changed.\n");
    atomic_write(&path, frontmatter::render(&fm, &body, None).as_bytes())?;
    rep.report_path = Some(rel_string(&v.root, &path));
    Ok(())
}
