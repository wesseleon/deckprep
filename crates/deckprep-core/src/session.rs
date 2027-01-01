//! Auto-save of the work not yet applied: proposed tags, covers, cues,
//! favourites, samples and imported playlists, per library. After a crash
//! (or a quit before Apply) the app offers to pick up where the user left off.
//! Sets, gigs and crates are saved on every change already (`planner`).

use crate::model::{Artwork, CuePoint, Playlist, Tags, TrackItem};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// What was changed on one track.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct TrackEdit {
    pub id: String,
    pub proposed: Tags,
    pub proposed_art: Option<Artwork>,
    pub cues: Vec<CuePoint>,
    pub favorite: bool,
    pub skip: bool,
    pub sample: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Session {
    pub root: String,
    /// Unix seconds.
    pub saved_at: i64,
    pub tracks: Vec<TrackEdit>,
    /// Playlists made in the app (imports); the stick's and folders' come back by themselves.
    pub playlists: Vec<Playlist>,
}

impl Session {
    pub fn is_empty(&self) -> bool {
        self.tracks.is_empty() && self.playlists.is_empty()
    }
}

fn edited(t: &TrackItem) -> bool {
    t.proposed != t.current || t.proposed_art.is_some() || t.cues != t.current_cues || t.favorite != t.current_favorite || t.skip || t.sample != t.current_sample
}

/// The unapplied work in a library.
pub fn capture(root: &Path, tracks: &[TrackItem], playlists: &[Playlist]) -> Session {
    Session {
        root: root.to_string_lossy().to_string(),
        saved_at: chrono::Utc::now().timestamp(),
        tracks: tracks
            .iter()
            .filter(|t| edited(t))
            .map(|t| TrackEdit {
                id: t.id.clone(),
                proposed: t.proposed.clone(),
                proposed_art: t.proposed_art.clone(),
                cues: t.cues.clone(),
                favorite: t.favorite,
                skip: t.skip,
                sample: t.sample,
            })
            .collect(),
        playlists: playlists.iter().filter(|p| p.source != "folder" && p.source != "stick").cloned().collect(),
    }
}

/// Where a library's session is kept.
pub fn file(cache: &Path, root: &Path) -> PathBuf {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    root.hash(&mut h);
    cache.join("sessions").join(format!("{:016x}.json", h.finish()))
}

/// Saves `s` (written next to it first, then moved into place), or removes
/// the file when there's nothing to keep.
pub fn save(path: &Path, s: &Session) -> std::io::Result<()> {
    if s.is_empty() {
        return match std::fs::remove_file(path) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        };
    }
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, serde_json::to_vec(s)?)?;
    std::fs::rename(tmp, path)
}

pub fn load(path: &Path) -> Option<Session> {
    serde_json::from_slice(&std::fs::read(path).ok()?).ok().filter(|s: &Session| !s.is_empty())
}

pub fn remove(path: &Path) {
    let _ = std::fs::remove_file(path);
}

/// Puts a saved session back onto a freshly scanned library. Tracks whose file
/// is gone are left out. Gives how many tracks got their edits back.
pub fn restore(s: &Session, tracks: &mut [TrackItem], playlists: &mut Vec<Playlist>) -> usize {
    let mut n = 0;
    for e in &s.tracks {
        if let Some(t) = tracks.iter_mut().find(|t| t.id == e.id) {
            t.proposed = e.proposed.clone();
            if e.proposed_art.as_ref().map(|a| Path::new(&a.path).exists()).unwrap_or(true) {
                t.proposed_art = e.proposed_art.clone();
            }
            t.cues = e.cues.clone();
            t.favorite = e.favorite;
            t.skip = e.skip;
            t.sample = e.sample;
            n += 1;
        }
    }
    for p in &s.playlists {
        if !playlists.iter().any(|x| x.id == p.id) {
            let mut p = p.clone();
            p.track_ids.retain(|id| tracks.iter().any(|t| &t.id == id));
            playlists.push(p);
        }
    }
    n
}

#[cfg(test)]
mod tests {
    use super::*;

    fn track(id: &str) -> TrackItem {
        serde_json::from_value(serde_json::json!({
            "id": id, "path": format!("/x/{id}"), "stickPath": format!("/{id}"), "fileName": id, "folder": "", "status": "ready",
            "info": { "duration": 200.0, "bitrate": 320, "sampleRate": 44100, "bitDepth": 16, "size": 1 }, "current": { "title": "Old" }, "proposed": { "title": "Old" }, "currentArt": null, "proposedArt": null,
            "analysis": null, "candidates": [], "pdbId": null, "fixExtension": null, "skip": false, "error": null
        }))
        .unwrap()
    }

    #[test]
    fn round_trip() {
        let dir = crate::testutil::dir("session");
        let root = Path::new("/Volumes/STICK");
        let mut tracks = vec![track("a.mp3"), track("b.mp3"), track("c.mp3")];
        tracks[0].proposed.title = "New".into();
        tracks[1].cues = vec![CuePoint { slot: 1, ms: 1000, ..Default::default() }];
        tracks[2].sample = true;
        let imported = Playlist { id: "sc:1".into(), name: "Imported".into(), source: "soundcloud".into(), url: None, track_ids: vec!["a.mp3".into(), "gone.mp3".into()], missing: vec![] };
        let folder = Playlist { id: "f".into(), name: "Folder".into(), source: "folder".into(), url: None, track_ids: vec![], missing: vec![] };
        let s = capture(root, &tracks, &[imported, folder.clone()]);
        assert_eq!(s.tracks.len(), 3);
        assert_eq!(s.playlists.len(), 1, "folder playlists come back from the scan");
        let path = file(&dir, root);
        save(&path, &s).unwrap();
        let back = load(&path).unwrap();
        assert_eq!(back.tracks, s.tracks);

        // A new scan: the edits go back on.
        let mut fresh = vec![track("a.mp3"), track("b.mp3"), track("c.mp3")];
        let mut lists = vec![folder];
        assert_eq!(restore(&back, &mut fresh, &mut lists), 3);
        assert_eq!(fresh[0].proposed.title, "New");
        assert_eq!(fresh[1].cues.len(), 1);
        assert!(fresh[2].sample);
        assert_eq!(lists.len(), 2);
        assert_eq!(lists[1].track_ids, vec!["a.mp3".to_string()], "tracks that are gone are dropped");

        // Nothing left to keep: the file goes.
        save(&path, &capture(root, &[track("a.mp3")], &[])).unwrap();
        assert!(!path.exists());
        assert!(load(&path).is_none());
    }
}
