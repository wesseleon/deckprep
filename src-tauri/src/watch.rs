//! Watches the open library's drive, so the list follows files that are
//! added, moved or deleted there (in Finder, say) while the app is open.
//! Unapplied work is saved first and put back after the rescan.

use crate::{settings, AppState};
use deckprep_core::{scan, session};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::mpsc;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};

/// Dropping it stops the watching.
pub struct Watcher {
    _inner: notify::RecommendedWatcher,
}

/// Is this a change the library cares about? Audio files only, and not the
/// export, Engine library or Deckprep's own temporary files.
pub fn relevant(root: &Path, p: &Path) -> bool {
    let rel = p.strip_prefix(root).unwrap_or(p);
    let skip_dir = rel.components().any(|c| {
        let n = c.as_os_str().to_string_lossy();
        n == "PIONEER" || n == "Engine Library" || n.starts_with('.') || n.ends_with(".deckprep-tmp")
    });
    !skip_dir && scan::is_audio(p)
}

pub fn start(app: &AppHandle, root: &Path) -> Option<Watcher> {
    use notify::Watcher as _;
    let (tx, rx) = mpsc::channel::<PathBuf>();
    let mut w = notify::recommended_watcher(move |res: notify::Result<notify::Event>| {
        if let Ok(ev) = res {
            if matches!(ev.kind, notify::EventKind::Access(_)) {
                return;
            }
            for p in ev.paths {
                let _ = tx.send(p);
            }
        }
    })
    .ok()?;
    w.watch(root, notify::RecursiveMode::Recursive).ok()?;
    let app = app.clone();
    let root = root.to_path_buf();
    std::thread::spawn(move || {
        // Wait for a relevant change, then for two quiet seconds, then rescan.
        while let Ok(p) = rx.recv() {
            if !relevant(&root, &p) {
                continue;
            }
            while rx.recv_timeout(Duration::from_secs(2)).is_ok() {}
            let state = app.state::<AppState>();
            if state.applying.load(Ordering::SeqCst) {
                continue;
            }
            // Still the open library?
            {
                let lib = state.library.lock().unwrap();
                if lib.root.as_deref() != Some(root.as_path()) {
                    return;
                }
                if lib.pending.is_none() {
                    let _ = session::save(&session::file(&settings::cache_dir(), &root), &session::capture(&root, &lib.tracks, &lib.playlists));
                }
            }
            let path = root.to_string_lossy().to_string();
            match tauri::async_runtime::block_on(crate::reopen(app.clone(), path)) {
                Ok(view) => {
                    let _ = app.emit("library-changed", view);
                    // open_library started a new watcher; this one's done.
                    return;
                }
                // The drive went away halfway, say: keep watching.
                Err(e) => eprintln!("rescan after a change: {e}"),
            }
        }
    });
    Some(Watcher { _inner: w })
}

#[cfg(test)]
mod tests {
    #[test]
    fn what_counts() {
        let root = std::path::Path::new("/Volumes/STICK");
        assert!(super::relevant(root, &root.join("House/a.mp3")));
        assert!(super::relevant(root, &root.join("House/b.M4A")));
        assert!(!super::relevant(root, &root.join("PIONEER/rekordbox/export.pdb")));
        assert!(!super::relevant(root, &root.join("House/.a.mp3")));
        assert!(!super::relevant(root, &root.join("Contents.deckprep-tmp/a.mp3")));
        assert!(!super::relevant(root, &root.join("House/cover.jpg")));
    }
}
