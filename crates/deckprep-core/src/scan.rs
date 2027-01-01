//! Finds the audio files in a folder or on a stick and works out which ones
//! the stick's existing library already covers.

use crate::artwork;
use crate::model::{Status, TrackItem};
use cdj_export::pdb;
use rayon::prelude::*;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// Formats CDJ / XDJ players play from USB.
/// Read on open. Names players don't know (.wave, .aifc, .alac) get the standard extension on Apply.
pub const AUDIO_EXTENSIONS: [&str; 11] = ["mp3", "m4a", "aac", "flac", "wav", "aif", "aiff", "aifc", "wave", "mp4", "alac"];

pub fn is_audio(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|e| AUDIO_EXTENSIONS.contains(&e.to_ascii_lowercase().as_str()))
        .unwrap_or(false)
}

/// Folders that are never music: the export itself and OS clutter.
pub fn skipped(name: &str) -> bool {
    name.starts_with('.')
        || name.starts_with("._")
        || matches!(name, "PIONEER" | "System Volume Information" | "$RECYCLE.BIN" | "Contents.deckprep-tmp")
}

pub struct Scan {
    pub root: PathBuf,
    pub tracks: Vec<TrackItem>,
    /// The stick's library as it was, if it had one.
    pub existing: Option<pdb::Export>,
}

/// "/Disco/x.mp3" for a file under `root`.
pub fn stick_path(root: &Path, file: &Path) -> String {
    let rel = file.strip_prefix(root).unwrap_or(file);
    let parts: Vec<String> = rel.components().map(|c| c.as_os_str().to_string_lossy().to_string()).collect();
    format!("/{}", parts.join("/"))
}

pub fn read_existing(root: &Path) -> Option<pdb::Export> {
    let bytes = std::fs::read(root.join("PIONEER/rekordbox/export.pdb")).ok()?;
    pdb::read(&bytes).ok()
}

/// Lists the audio files under `root`, reads their tags and artwork
/// (into `cache`), and marks each one Ready, New or Outdated against the
/// stick's export.pdb. `progress(done, total)` is called as files are read.
pub fn scan(root: &Path, cache: &Path, progress: &(dyn Fn(usize, usize) + Sync)) -> Result<Scan, String> {
    if !root.is_dir() {
        return Err(format!("{} is not a folder", root.display()));
    }
    let files: Vec<PathBuf> = walkdir::WalkDir::new(root)
        .follow_links(false)
        .into_iter()
        .filter_entry(|e| e.depth() == 0 || !skipped(&e.file_name().to_string_lossy()))
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_file() && is_audio(e.path()))
        .map(|e| e.into_path())
        .collect();

    let existing = read_existing(root);
    let by_path: HashMap<String, &pdb::Track> =
        existing.as_ref().map(|e| e.tracks.iter().map(|t| (t.file_path.clone(), t)).collect()).unwrap_or_default();
    let keys: HashMap<u32, &str> = existing.as_ref().map(|e| e.keys.iter().map(|(i, n)| (*i, n.as_str())).collect()).unwrap_or_default();
    let genres: HashMap<u32, &str> = existing.as_ref().map(|e| e.genres.iter().map(|(i, n)| (*i, n.as_str())).collect()).unwrap_or_default();
    // Tracks in the stick's "Samples" playlist are samples.
    let samples: std::collections::HashSet<u32> = existing
        .as_ref()
        .and_then(|e| {
            let node = e.nodes.iter().find(|n| !n.is_folder && n.parent_id == 0 && n.name == crate::export::SAMPLES)?;
            e.entries.iter().find(|(id, _)| *id == node.id).map(|(_, ts)| ts.iter().copied().collect())
        })
        .unwrap_or_default();

    let total = files.len();
    let done = std::sync::atomic::AtomicUsize::new(0);
    let mut tracks: Vec<TrackItem> = files
        .par_iter()
        .map(|file| {
            let sp = stick_path(root, file);
            let id = sp.trim_start_matches('/').to_string();
            let file_name = file.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            let folder = id.split('/').next().filter(|_| id.contains('/')).unwrap_or("").to_string();
            let mut item = TrackItem {
                id,
                path: file.to_string_lossy().to_string(),
                stick_path: sp.clone(),
                file_name,
                folder,
                status: Status::New,
                info: Default::default(),
                current: Default::default(),
                proposed: Default::default(),
                current_art: None,
                proposed_art: None,
                analysis: crate::analyze::load_analysis(cache, file),
                candidates: vec![],
                pdb_id: None,
                fix_extension: None,
                convert_to: None,
                skip: false,
                error: None,
                current_cues: vec![],
                favorite: false,
                current_favorite: false,
                sample: false,
                current_sample: false,
                cues: vec![],
                analyze_path: String::new(),
            };
            let ext = file.extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
            match crate::tags::sniff(file) {
                Some(real) => {
                    let same = ext == real || (real == "aiff" && ext == "aif") || (real == "m4a" && (ext == "mp4" || ext == "aac"));
                    if !same {
                        item.fix_extension = Some(real.to_string());
                    }
                }
                None => item.error = Some("Players can't play this file's format".into()),
            }
            match crate::tags::read(file) {
                Ok(r) => {
                    item.current = r.tags;
                    item.info = r.info;
                    if let Some(pic) = r.picture {
                        item.current_art = artwork::store(cache, &pic, "file").ok();
                    }
                }
                Err(e) => {
                    item.error = Some(format!("Couldn't read tags: {e}"));
                    item.info.size = std::fs::metadata(file).map(|m| m.len()).unwrap_or(0);
                }
            }
            if item.current.title.is_empty() {
                let (artist, title) = crate::tags::parse_file_name(&item.file_name);
                item.proposed.title = title;
                if item.current.artist.is_empty() {
                    item.proposed.artist = artist;
                }
            }
            if let Some(t) = by_path.get(&sp) {
                item.pdb_id = Some(t.id);
                item.current_favorite = t.rating >= 5;
                item.favorite = item.current_favorite;
                item.current_sample = samples.contains(&t.id);
                item.sample = item.current_sample;
                let analysis_ok = !t.analyze_path.is_empty() && root.join(t.analyze_path.trim_start_matches('/')).is_file();
                let same_size = t.file_size as u64 == item.info.size.min(u32::MAX as u64);
                item.status = if analysis_ok && same_size { Status::Ready } else { Status::Outdated };
                if analysis_ok {
                    item.analyze_path = t.analyze_path.clone();
                    // The cues rekordbox (or an earlier apply) put on the stick, so they show and are kept.
                    let dat_path = root.join(t.analyze_path.trim_start_matches('/'));
                    let dat = std::fs::read(&dat_path).ok();
                    let ext = std::fs::read(dat_path.with_extension("EXT")).ok();
                    item.current_cues = cdj_export::anlz::read_cues(dat.as_deref(), ext.as_deref()).iter().map(crate::model::CuePoint::from_anlz).collect();
                    item.cues = item.current_cues.clone();
                }
                // What the stick knows and the file doesn't: its BPM, key, genre.
                let stick_bpm = (t.bpm_x100 > 0).then(|| t.bpm_x100 as f64 / 100.0);
                match (item.current.bpm, stick_bpm) {
                    (None, Some(b)) => item.proposed.bpm = Some(b),
                    // Tags often hold whole BPMs only (ID3); the stick's two
                    // decimals are the same tempo, more precisely.
                    (Some(tag), Some(b)) if (tag - b).abs() < 0.5 => item.current.bpm = Some(b),
                    _ => {}
                }
                if item.current.key.is_empty() {
                    if let Some(k) = keys.get(&t.key_id).and_then(|k| crate::keys::to_camelot(k)) {
                        item.proposed.key = k;
                    }
                }
                if item.current.genre.is_empty() {
                    if let Some(g) = genres.get(&t.genre_id) {
                        item.proposed.genre = g.to_string();
                    }
                }
            }
            let n = done.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
            progress(n, total);
            item
        })
        .collect();
    // File names are "Artist - Title" or "Title - Artist". Learn which from
    // the tagged files in each folder, and swap the guesses where needed.
    let norm = |s: &str| s.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect::<String>();
    let mut votes: HashMap<String, (i32, i32)> = HashMap::new();
    for t in &tracks {
        if t.current.artist.is_empty() {
            continue;
        }
        let (a, b) = crate::tags::parse_file_name(&t.file_name);
        if a.is_empty() {
            continue;
        }
        let artist = norm(&t.current.artist);
        let v = votes.entry(t.folder.clone()).or_default();
        if norm(&a) == artist {
            v.0 += 1;
        } else if norm(&b) == artist {
            v.1 += 1;
        }
    }
    for t in &mut tracks {
        let (artist_first, title_first) = votes.get(&t.folder).copied().unwrap_or_default();
        if title_first > artist_first && t.current.title.is_empty() && t.current.artist.is_empty() && !t.proposed.artist.is_empty() {
            std::mem::swap(&mut t.proposed.artist, &mut t.proposed.title);
        }
    }

    // Merge: `proposed` starts as current, plus the guesses filled in above.
    for t in &mut tracks {
        let guesses = std::mem::take(&mut t.proposed);
        t.proposed = t.current.clone();
        if t.proposed.title.is_empty() {
            t.proposed.title = guesses.title;
        }
        if t.proposed.artist.is_empty() {
            t.proposed.artist = guesses.artist;
        }
        if t.proposed.bpm.is_none() {
            t.proposed.bpm = guesses.bpm;
        }
        if t.proposed.key.is_empty() {
            t.proposed.key = guesses.key;
        }
        if t.proposed.genre.is_empty() {
            t.proposed.genre = guesses.genre;
        }
    }
    tracks.sort_by(|a, b| a.id.to_lowercase().cmp(&b.id.to_lowercase()));
    Ok(Scan { root: root.to_path_buf(), tracks, existing })
}
