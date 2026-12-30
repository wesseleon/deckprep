//! What other DJ apps already know about the music: tags, cue points, ratings and
//! playlists, from rekordbox (its XML export), Traktor (`collection.nml`) and Serato
//! (its `_Serato_` folder and the cues it keeps inside each file).
//!
//! Nothing is written here: an import fills in what the open tracks are missing and
//! adds the playlists, and everything shows up for review before Apply.

use crate::matching;
use crate::model::{CuePoint, Playlist, RemoteTrack, Tags, TrackItem};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

pub mod rekordbox;
pub mod serato;
pub mod traktor;

/// One track as the other app lists it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Entry {
    /// The app's own id for the track, which its playlists refer to.
    pub key: String,
    pub path: Option<PathBuf>,
    pub tags: Tags,
    pub duration: Option<f64>,
    pub cues: Vec<CuePoint>,
    /// 0–5 stars.
    pub stars: u8,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct List {
    /// Folders and name, as "Gigs / Friday".
    pub name: String,
    pub keys: Vec<String>,
}

#[derive(Debug, Clone, Default)]
pub struct Collection {
    /// "rekordbox", "traktor" or "serato".
    pub app: String,
    pub entries: Vec<Entry>,
    pub lists: Vec<List>,
}

/// What an import did, for the message afterwards.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Summary {
    pub app: String,
    /// Tracks in the other app's library.
    pub found: usize,
    /// Of those, the ones that are open here.
    pub matched: usize,
    /// Tracks that got details they were missing.
    pub details: usize,
    /// Tracks that got cue points.
    pub cues: usize,
    pub favorites: usize,
    pub playlists: usize,
    /// Every track that changed.
    pub ids: Vec<String>,
}

/// Reads a library: a rekordbox `.xml`, a Traktor `.nml`, or a `_Serato_` folder
/// (or the drive or folder that holds one).
pub fn read(path: &Path) -> Result<Collection, String> {
    if path.is_dir() {
        let dir = if path.file_name().is_some_and(|n| n == "_Serato_") { path.to_path_buf() } else { path.join("_Serato_") };
        if dir.is_dir() {
            return serato::read(&dir);
        }
        return Err("This folder has no Serato library (_Serato_).".into());
    }
    let text = || std::fs::read_to_string(path).map_err(|e| format!("Can't read {}: {e}", path.display()));
    match path.extension().and_then(|e| e.to_str()).map(|e| e.to_ascii_lowercase()).as_deref() {
        Some("nml") => traktor::parse(&text()?),
        Some("xml") => rekordbox::parse(&text()?),
        _ => Err("Choose a rekordbox XML file, a Traktor collection.nml or a _Serato_ folder.".into()),
    }
}

/// Libraries found in their usual places on this computer, as (app, path).
/// rekordbox keeps its own library encrypted; it needs File → Export Collection in xml format.
pub fn find() -> Vec<(String, PathBuf)> {
    let mut out = vec![];
    let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).map(PathBuf::from);
    let Some(home) = home else { return out };
    // Traktor: Documents/Native Instruments/Traktor 3.x.x/collection.nml, newest version first.
    if let Ok(dirs) = std::fs::read_dir(home.join("Documents").join("Native Instruments")) {
        let mut found: Vec<PathBuf> = dirs.flatten().map(|d| d.path()).filter(|p| p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with("Traktor"))).map(|p| p.join("collection.nml")).filter(|p| p.is_file()).collect();
        found.sort();
        if let Some(p) = found.pop() {
            out.push(("traktor".into(), p));
        }
    }
    let serato = home.join("Music").join("_Serato_");
    if serato.join("database V2").is_file() {
        out.push(("serato".into(), serato));
    }
    for name in ["rekordbox.xml", "Documents/rekordbox.xml", "Music/rekordbox.xml", "Desktop/rekordbox.xml"] {
        let p = home.join(name);
        if p.is_file() {
            out.push(("rekordbox".into(), p));
            break;
        }
    }
    out
}

fn file_key(p: &Path) -> Option<String> {
    p.file_name().and_then(|n| n.to_str()).map(|n| n.to_lowercase())
}

/// How many path parts two paths share from the end: "House/a.mp3" and
/// "/Users/me/Music/House/a.mp3" share two.
fn shared_tail(a: &Path, b: &Path) -> usize {
    let lower = |p: &Path| p.components().rev().map(|c| c.as_os_str().to_string_lossy().to_lowercase()).collect::<Vec<_>>();
    lower(a).iter().zip(lower(b).iter()).take_while(|(x, y)| x == y).count()
}

/// The open track this entry is: by file name (and as much of the path as matches),
/// else by artist, title and length.
fn find_track(e: &Entry, tracks: &[TrackItem], by_name: &HashMap<String, Vec<usize>>, taken: &std::collections::HashSet<usize>) -> Option<usize> {
    if let Some(p) = &e.path {
        if let Some(list) = file_key(p).and_then(|k| by_name.get(&k)) {
            let best = list.iter().filter(|i| !taken.contains(i)).max_by_key(|&&i| shared_tail(p, Path::new(&tracks[i].path)));
            if let Some(&i) = best {
                return Some(i);
            }
        }
    }
    if e.tags.title.trim().is_empty() {
        return None;
    }
    tracks
        .iter()
        .enumerate()
        .filter(|(i, _)| !taken.contains(i))
        .map(|(i, t)| (i, matching::score(&t.proposed, Some(t.info.duration), &e.tags, e.duration)))
        .filter(|(_, s)| *s >= 0.85)
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(i, _)| i)
}

/// Fills `to`'s empty fields from `from`. True if anything changed.
fn fill(to: &mut Tags, from: &Tags) -> bool {
    let before = to.clone();
    let text = |t: &mut String, f: &String| {
        if t.trim().is_empty() && !f.trim().is_empty() {
            *t = f.trim().to_string();
        }
    };
    text(&mut to.title, &from.title);
    text(&mut to.artist, &from.artist);
    text(&mut to.album_artist, &from.album_artist);
    text(&mut to.album, &from.album);
    text(&mut to.genre, &from.genre);
    text(&mut to.label, &from.label);
    text(&mut to.remixer, &from.remixer);
    text(&mut to.comment, &from.comment);
    text(&mut to.isrc, &from.isrc);
    text(&mut to.key, &from.key);
    to.track_number = to.track_number.or(from.track_number);
    to.disc_number = to.disc_number.or(from.disc_number);
    to.year = to.year.or(from.year);
    to.bpm = to.bpm.or(from.bpm.filter(|b| *b > 0.0));
    *to != before
}

/// Hot cues A–H and memory cues, in order, one per hot cue slot.
fn tidy(mut cues: Vec<CuePoint>) -> Vec<CuePoint> {
    cues.retain(|c| c.slot <= 8);
    cues.sort_by_key(|c| (c.slot == 0, c.slot, c.ms));
    cues.dedup_by(|a, b| a.slot != 0 && a.slot == b.slot);
    cues
}

/// Brings a library into the open tracks: missing details, cues where a track has none,
/// five stars as a favourite, and the playlists. `cues_of` reads cues kept inside the
/// files themselves (Serato), for the tracks that matched.
pub fn apply(c: &Collection, tracks: &mut [TrackItem], cues_of: Option<&dyn Fn(&Path) -> Vec<CuePoint>>) -> (Summary, Vec<Playlist>) {
    let mut by_name: HashMap<String, Vec<usize>> = HashMap::new();
    for (i, t) in tracks.iter().enumerate() {
        if let Some(k) = file_key(Path::new(&t.path)) {
            by_name.entry(k).or_default().push(i);
        }
    }
    let mut taken = std::collections::HashSet::new();
    let mut at: HashMap<&str, usize> = HashMap::new();
    let mut s = Summary { app: c.app.clone(), found: c.entries.len(), ..Default::default() };
    let mut changed = std::collections::BTreeSet::new();
    for e in &c.entries {
        let Some(i) = find_track(e, tracks, &by_name, &taken) else { continue };
        taken.insert(i);
        at.insert(e.key.as_str(), i);
        s.matched += 1;
        let t = &mut tracks[i];
        if fill(&mut t.proposed, &e.tags) {
            s.details += 1;
            changed.insert(t.id.clone());
        }
        if t.cues.is_empty() {
            let cues = if e.cues.is_empty() { cues_of.map(|f| f(Path::new(&t.path))).unwrap_or_default() } else { e.cues.clone() };
            let cues = tidy(cues);
            if !cues.is_empty() {
                t.cues = cues;
                s.cues += 1;
                changed.insert(t.id.clone());
            }
        }
        if e.stars >= 5 && !t.favorite {
            t.favorite = true;
            s.favorites += 1;
            changed.insert(t.id.clone());
        }
    }
    let mut playlists = vec![];
    let entries: HashMap<&str, &Entry> = c.entries.iter().map(|e| (e.key.as_str(), e)).collect();
    for l in &c.lists {
        let mut ids = vec![];
        let mut missing = vec![];
        for k in &l.keys {
            match at.get(k.as_str()) {
                Some(&i) => {
                    if !ids.contains(&tracks[i].id) {
                        ids.push(tracks[i].id.clone());
                    }
                }
                None => {
                    if let Some(e) = entries.get(k.as_str()) {
                        missing.push(RemoteTrack { source: c.app.clone(), tags: e.tags.clone(), duration: e.duration, artwork_url: None, url: None });
                    }
                }
            }
        }
        if ids.is_empty() {
            continue;
        }
        playlists.push(Playlist { id: format!("{}:{}", c.app, l.name), name: l.name.clone(), source: c.app.clone(), url: None, track_ids: ids, missing });
    }
    s.playlists = playlists.len();
    s.ids = changed.into_iter().collect();
    (s, playlists)
}

/// "%20" and friends back to text.
pub(crate) fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn track(path: &str, artist: &str, title: &str) -> TrackItem {
        let mut t: TrackItem = serde_json::from_value(serde_json::json!({
            "id": path.trim_start_matches('/'), "path": path, "stickPath": path, "fileName": Path::new(path).file_name().unwrap().to_str().unwrap(),
            "folder": "", "status": "new",
            "info": { "format": "mp3", "duration": 300.0, "sampleRate": 44100, "bitDepth": 16, "bitrate": 320, "lossless": false, "size": 1 },
            "current": {}, "proposed": {}, "currentArt": null, "proposedArt": null, "analysis": null, "candidates": [],
            "pdbId": null, "fixExtension": null, "skip": false, "error": null
        }))
        .unwrap();
        t.proposed.artist = artist.into();
        t.proposed.title = title.into();
        t.current = t.proposed.clone();
        t
    }

    #[test]
    fn percent_decoding() {
        assert_eq!(percent_decode("a%20b%C3%A9%2"), "a bé%2");
    }

    #[test]
    fn matches_by_file_name_and_path() {
        let mut tracks = vec![track("/Volumes/S/House/a.mp3", "", ""), track("/Volumes/S/Disco/a.mp3", "", ""), track("/Volumes/S/b.mp3", "X", "Song")];
        let c = Collection {
            app: "rekordbox".into(),
            entries: vec![
                Entry { key: "1".into(), path: Some("/Users/me/Music/Disco/a.mp3".into()), tags: Tags { genre: "Disco".into(), ..Default::default() }, stars: 5, ..Default::default() },
                Entry { key: "2".into(), path: Some("/elsewhere/renamed.mp3".into()), tags: Tags { artist: "X".into(), title: "Song".into(), ..Default::default() }, duration: Some(301.0), cues: vec![CuePoint { slot: 1, ms: 500, ..Default::default() }], ..Default::default() },
                Entry { key: "3".into(), path: Some("/nowhere/c.mp3".into()), tags: Tags { artist: "Nobody".into(), title: "Here".into(), ..Default::default() }, ..Default::default() },
            ],
            lists: vec![List { name: "Friday".into(), keys: vec!["2".into(), "1".into(), "3".into()] }],
        };
        let (s, pls) = apply(&c, &mut tracks, None);
        assert_eq!((s.found, s.matched, s.details, s.cues, s.favorites, s.playlists), (3, 2, 1, 1, 1, 1));
        assert_eq!(tracks[1].proposed.genre, "Disco");
        assert!(tracks[1].favorite && !tracks[0].favorite);
        assert_eq!(tracks[2].cues.len(), 1);
        assert_eq!(pls[0].track_ids, vec!["Volumes/S/b.mp3".to_string(), "Volumes/S/Disco/a.mp3".to_string()]);
        assert_eq!(pls[0].missing.len(), 1);
    }

    #[test]
    fn keeps_what_the_track_has() {
        let mut tracks = vec![track("/S/a.mp3", "Mine", "Title")];
        tracks[0].cues = vec![CuePoint { slot: 2, ms: 9, ..Default::default() }];
        let c = Collection {
            app: "traktor".into(),
            entries: vec![Entry { key: "k".into(), path: Some("/x/a.mp3".into()), tags: Tags { artist: "Theirs".into(), ..Default::default() }, cues: vec![CuePoint { slot: 1, ms: 1, ..Default::default() }], ..Default::default() }],
            lists: vec![],
        };
        let (s, _) = apply(&c, &mut tracks, None);
        assert_eq!(tracks[0].proposed.artist, "Mine");
        assert_eq!(tracks[0].cues[0].slot, 2);
        assert_eq!((s.details, s.cues), (0, 0));
    }
}
