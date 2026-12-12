//! Live file watcher (notify) with a small debounce. Reports changed paths in batches.
use notify::{Event, RecommendedWatcher, RecursiveMode, Watcher};
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::Duration;

pub struct VaultWatcher {
    _watcher: RecommendedWatcher,
}

fn interesting(p: &Path) -> bool {
    let s = p.to_string_lossy();
    if s.contains(".tmp-") {
        return false;
    }
    !p.components().any(|c| {
        let n = c.as_os_str().to_string_lossy();
        n == ".trash" || n == ".git" || n == ".teknote-cache"
    })
}

/// Watch root (and extra folders) recursively. on_change gets each debounced batch of paths.
pub fn watch<F>(roots: &[PathBuf], debounce: Duration, on_change: F) -> notify::Result<VaultWatcher>
where
    F: Fn(Vec<PathBuf>) + Send + 'static,
{
    let (tx, rx) = mpsc::channel::<PathBuf>();
    let mut watcher = notify::recommended_watcher(move |res: notify::Result<Event>| {
        if let Ok(ev) = res {
            // Opening or reading a file is not a change.
            if matches!(ev.kind, notify::EventKind::Access(_)) {
                return;
            }
            for p in ev.paths {
                let _ = tx.send(p);
            }
        }
    })?;
    for r in roots {
        if r.is_dir() {
            watcher.watch(r, RecursiveMode::Recursive)?;
        }
    }
    std::thread::spawn(move || {
        while let Ok(first) = rx.recv() {
            let mut batch = vec![first];
            while let Ok(p) = rx.recv_timeout(debounce) {
                batch.push(p);
            }
            batch.retain(|p| interesting(p));
            batch.sort();
            batch.dedup();
            if !batch.is_empty() {
                on_change(batch);
            }
        }
    });
    Ok(VaultWatcher { _watcher: watcher })
}
