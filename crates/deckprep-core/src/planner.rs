//! Planning sets: chapters (warm-up, build, peak…) with an energy and tempo
//! curve each, chained into a night; gigs with a slot those sets fill; and
//! smart crates, saved filters over the library.
//!
//! Everything here is saved per library, and on the stick in
//! `PIONEER/DECKPREP/planner.json` when changes are applied, so it travels with it.

use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::path::{Path, PathBuf};

use crate::mix;
use crate::model::TrackItem;

/// The kinds of chapter a night is made of.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ChapterKind {
    WarmUp,
    Opening,
    Build,
    Peak,
    AfterPeak,
    Closing,
    Sunrise,
    BackToBack,
}

/// How a chapter goes: energy (1–10) from start to end, and its tempo range.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Curve {
    pub energy: (f64, f64),
    /// Share of the library's tempo range, 0 = slowest, 1 = fastest, from start to end.
    pub tempo: (f64, f64),
}

impl ChapterKind {
    pub const ALL: [ChapterKind; 8] =
        [ChapterKind::WarmUp, ChapterKind::Opening, ChapterKind::Build, ChapterKind::Peak, ChapterKind::AfterPeak, ChapterKind::Closing, ChapterKind::Sunrise, ChapterKind::BackToBack];

    pub fn name(self) -> &'static str {
        match self {
            ChapterKind::WarmUp => "Warm-Up",
            ChapterKind::Opening => "Opening",
            ChapterKind::Build => "Build",
            ChapterKind::Peak => "Peak Time",
            ChapterKind::AfterPeak => "After the Peak",
            ChapterKind::Closing => "Closing",
            ChapterKind::Sunrise => "Sunrise",
            ChapterKind::BackToBack => "Back to Back",
        }
    }

    pub fn curve(self) -> Curve {
        let c = |e0, e1, t0, t1| Curve { energy: (e0, e1), tempo: (t0, t1) };
        match self {
            ChapterKind::WarmUp => c(2.5, 4.5, 0.0, 0.3),
            ChapterKind::Opening => c(4.0, 5.5, 0.25, 0.45),
            ChapterKind::Build => c(5.0, 7.5, 0.4, 0.7),
            ChapterKind::Peak => c(7.5, 9.5, 0.6, 1.0),
            ChapterKind::AfterPeak => c(8.0, 6.0, 0.7, 0.5),
            ChapterKind::Closing => c(6.0, 4.0, 0.5, 0.3),
            ChapterKind::Sunrise => c(4.0, 2.5, 0.3, 0.1),
            // Trading tracks: the middle, with room to move.
            ChapterKind::BackToBack => c(5.5, 7.0, 0.4, 0.7),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Chapter {
    pub kind: ChapterKind,
    pub minutes: u32,
    /// Track ids, in order. Filled by [`plan`].
    #[serde(default)]
    pub track_ids: Vec<String>,
}

/// A planned set: chapters of tracks in order, and how each pair is mixed.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Set {
    pub id: String,
    pub name: String,
    pub chapters: Vec<Chapter>,
    /// The style chosen for each handover, by "fromId>toId"; missing = the suggested one.
    #[serde(default)]
    pub styles: Vec<(String, mix::Style)>,
}

impl Set {
    pub fn track_ids(&self) -> Vec<String> {
        self.chapters.iter().flat_map(|c| c.track_ids.iter().cloned()).collect()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Gig {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub venue: String,
    /// "2026-12-31".
    #[serde(default)]
    pub date: String,
    /// Start of the slot, "23:00".
    #[serde(default)]
    pub start: String,
    pub slot_minutes: u32,
    #[serde(default)]
    pub set_ids: Vec<String>,
}

/// A saved filter. Empty or zero fields don't filter.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SmartCrate {
    pub id: String,
    pub name: String,
    pub genres: Vec<String>,
    pub bpm_min: f64,
    pub bpm_max: f64,
    pub energy_min: u8,
    pub energy_max: u8,
    /// Camelot keys; also matches their neighbours when `key_neighbours` is set.
    pub keys: Vec<String>,
    pub key_neighbours: bool,
    pub year_min: u32,
    pub year_max: u32,
    /// Only tracks added in the last this many days (by the file's date). 0 = any.
    pub added_days: u32,
    pub favourites: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Planner {
    pub sets: Vec<Set>,
    pub gigs: Vec<Gig>,
    pub crates: Vec<SmartCrate>,
}

/// Where the planner lives on a stick or folder.
pub fn stick_file(root: &Path) -> PathBuf {
    root.join("PIONEER/DECKPREP/planner.json")
}

/// The working copy between Apply runs, in the app's cache, one per library.
pub fn cache_file(cache: &Path, root: &Path) -> PathBuf {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    root.hash(&mut h);
    cache.join("planner").join(format!("{:016x}.json", h.finish()))
}

pub fn load(path: &Path) -> Option<Planner> {
    serde_json::from_slice(&std::fs::read(path).ok()?).ok()
}

pub fn save(path: &Path, p: &Planner) -> std::io::Result<()> {
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d)?;
    }
    let tmp = path.with_extension("json.deckprep-tmp");
    std::fs::write(&tmp, serde_json::to_vec_pretty(p).unwrap_or_default())?;
    std::fs::rename(tmp, path)
}

/// The cached copy if there is one (it has the latest edits), else the stick's.
pub fn load_for(cache: &Path, root: &Path) -> Planner {
    load(&cache_file(cache, root)).or_else(|| load(&stick_file(root))).unwrap_or_default()
}

/// Does a track pass a smart crate's filter? `added_days_ago` is the file's age.
pub fn matches(c: &SmartCrate, t: &TrackItem, added_days_ago: Option<u32>) -> bool {
    if t.sample {
        return false;
    }
    let p = &t.proposed;
    if !c.genres.is_empty() && !c.genres.iter().any(|g| g.eq_ignore_ascii_case(p.genre.trim())) {
        return false;
    }
    let bpm = p.bpm.or(t.analysis.as_ref().map(|a| a.bpm)).unwrap_or(0.0);
    if (c.bpm_min > 0.0 && bpm < c.bpm_min) || (c.bpm_max > 0.0 && bpm > c.bpm_max) {
        return false;
    }
    let energy = t.analysis.as_ref().map(|a| a.energy).unwrap_or(0);
    if (c.energy_min > 0 && energy < c.energy_min) || (c.energy_max > 0 && energy > c.energy_max) {
        return false;
    }
    if !c.keys.is_empty() {
        let k = p.key.as_str();
        let ok = c.keys.iter().any(|want| want == k || (c.key_neighbours && mix::key_match(want, k).0 >= 2));
        if !ok {
            return false;
        }
    }
    let year = p.year.unwrap_or(0) as u32;
    if (c.year_min > 0 && year < c.year_min) || (c.year_max > 0 && (year == 0 || year > c.year_max)) {
        return false;
    }
    if c.added_days > 0 && added_days_ago.map_or(true, |d| d > c.added_days) {
        return false;
    }
    !c.favourites || t.favorite
}

/// What the planner needs to know about a track.
#[derive(Debug, Clone, PartialEq)]
pub struct Pick {
    pub id: String,
    pub bpm: f64,
    pub key: String,
    pub energy: f64,
    pub duration: f64,
}

impl Pick {
    pub fn of(t: &TrackItem) -> Option<Pick> {
        let a = t.analysis.as_ref()?;
        let bpm = t.proposed.bpm.unwrap_or(a.bpm);
        (bpm > 0.0 && a.duration > 30.0).then(|| Pick { id: t.id.clone(), bpm, key: t.proposed.key.clone(), energy: a.energy as f64, duration: a.duration })
    }
}

/// Seconds of each track that are heard on their own: the rest overlaps the next one.
/// About 32 bars at 124 BPM: the length of a long blend.
pub const OVERLAP: f64 = 60.0;

/// Fills each chapter with tracks from `pool`, in order, to its length (to the minute where
/// the library allows). Each next track is the one that best fits the chapter's energy and
/// tempo at that moment, mixes with the last one in key, and moves the tempo least.
/// No track is used twice. Tracks already in a chapter are kept and planned around.
pub fn plan(pool: &[Pick], chapters: &mut [Chapter]) {
    if pool.is_empty() {
        return;
    }
    let (lo, hi) = pool.iter().fold((f64::MAX, 0f64), |(l, h), p| (l.min(p.bpm), h.max(p.bpm)));
    let span = (hi - lo).max(1.0);
    let mut used: HashSet<String> = chapters.iter().flat_map(|c| c.track_ids.iter().cloned()).collect();
    let by_id = |id: &str| pool.iter().find(|p| p.id == id);
    let mut last: Option<Pick> = chapters.iter().flat_map(|c| c.track_ids.iter()).last().and_then(|id| by_id(id).cloned());

    for ch in chapters.iter_mut() {
        let target = ch.minutes as f64 * 60.0;
        let curve = ch.kind.curve();
        let mut heard: f64 = ch.track_ids.iter().filter_map(|id| by_id(id)).map(|p| (p.duration - OVERLAP).max(30.0)).sum();
        while heard < target - 30.0 {
            let at = (heard / target).clamp(0.0, 1.0);
            let want_e = curve.energy.0 + (curve.energy.1 - curve.energy.0) * at;
            let want_t = lo + span * (curve.tempo.0 + (curve.tempo.1 - curve.tempo.0) * at);
            let left = target - heard;
            let best = pool.iter().filter(|p| !used.contains(&p.id)).min_by(|a, b| {
                let cost = |p: &Pick| {
                    let mut c = (p.energy - want_e).abs() * 1.0 + (p.bpm - want_t).abs() / span * 4.0;
                    if let Some(l) = &last {
                        c += (3 - mix::key_match(&l.key, &p.key).0) as f64 * 0.8;
                        let ratio = [1.0, 2.0, 0.5].into_iter().map(|r| (p.bpm * r - l.bpm).abs()).fold(f64::MAX, f64::min);
                        c += (ratio / l.bpm * 100.0 / 4.0).powi(2).min(6.0);
                    }
                    // Near the end, a track that brings the chapter closest to its length.
                    if left < 600.0 {
                        c += ((p.duration - OVERLAP).max(30.0) - left).abs() / 120.0;
                    }
                    c
                };
                cost(a).total_cmp(&cost(b))
            });
            let Some(p) = best.cloned() else { break };
            let would = heard + (p.duration - OVERLAP).max(30.0);
            // Stop when one more would overshoot by more than stopping short does.
            if would - target > target - heard && !ch.track_ids.is_empty() {
                break;
            }
            heard = would;
            used.insert(p.id.clone());
            ch.track_ids.push(p.id.clone());
            last = Some(p);
        }
    }
}

/// How long the chapter plays with [`OVERLAP`] between tracks, seconds.
pub fn length(pool: &[Pick], ids: &[String]) -> f64 {
    ids.iter().filter_map(|id| pool.iter().find(|p| &p.id == id)).map(|p| (p.duration - OVERLAP).max(30.0)).sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn library() -> Vec<Pick> {
        // 120 tracks of 5–7 minutes, energy 1–10, 100–140 BPM, all keys.
        (0..120)
            .map(|i| Pick {
                id: format!("t{i}"),
                bpm: 100.0 + (i * 7 % 41) as f64,
                key: format!("{}{}", i % 12 + 1, if i % 2 == 0 { "A" } else { "B" }),
                energy: (i % 10 + 1) as f64,
                duration: 300.0 + (i * 13 % 120) as f64,
            })
            .collect()
    }

    #[test]
    fn chapters_fill_to_the_minute() {
        let pool = library();
        let mut night: Vec<Chapter> = [(ChapterKind::WarmUp, 60), (ChapterKind::Build, 45), (ChapterKind::Peak, 60), (ChapterKind::Closing, 30)]
            .into_iter()
            .map(|(kind, minutes)| Chapter { kind, minutes, track_ids: vec![] })
            .collect();
        plan(&pool, &mut night);
        let mut all = HashSet::new();
        for ch in &night {
            let secs = length(&pool, &ch.track_ids);
            assert!((secs - ch.minutes as f64 * 60.0).abs() <= 150.0, "{:?}: {secs} s for {} min", ch.kind, ch.minutes);
            for id in &ch.track_ids {
                assert!(all.insert(id.clone()), "{id} used twice");
            }
        }
        // The peak is more energetic than the warm-up.
        let avg = |ch: &Chapter| ch.track_ids.iter().map(|id| pool.iter().find(|p| &p.id == id).unwrap().energy).sum::<f64>() / ch.track_ids.len() as f64;
        assert!(avg(&night[2]) > avg(&night[0]) + 2.0);
    }

    #[test]
    fn smart_crate_filters() {
        let mut t: TrackItem = serde_json::from_value(serde_json::json!({
            "id": "a.mp3", "path": "/a.mp3", "stickPath": "/a.mp3", "fileName": "a.mp3", "folder": "", "status": "new",
            "info": {"duration": 300.0, "bitrate": 320, "sampleRate": 44100, "bitDepth": 16, "size": 1, "format": "mp3", "lossless": false},
            "current": {}, "proposed": {"genre": "Deep House", "bpm": 122.0, "key": "8A", "year": 2019},
            "currentArt": null, "proposedArt": null, "analysis": null, "candidates": [],
            "pdbId": null, "fixExtension": null, "skip": false, "error": null
        }))
        .unwrap();
        let c = SmartCrate { genres: vec!["deep house".into()], bpm_min: 120.0, bpm_max: 124.0, keys: vec!["9A".into()], key_neighbours: true, year_min: 2015, ..Default::default() };
        assert!(matches(&c, &t, None));
        t.proposed.bpm = Some(126.0);
        assert!(!matches(&c, &t, None));
        t.proposed.bpm = Some(122.0);
        assert!(!matches(&SmartCrate { favourites: true, ..Default::default() }, &t, None));
        assert!(!matches(&SmartCrate { added_days: 30, ..Default::default() }, &t, Some(40)));
        assert!(matches(&SmartCrate { added_days: 30, ..Default::default() }, &t, Some(3)));
    }

    #[test]
    fn saves_and_loads() {
        let dir = std::env::temp_dir().join(format!("deckprep-planner-{}", std::process::id()));
        let p = Planner {
            sets: vec![Set { id: "s1".into(), name: "Friday".into(), chapters: vec![Chapter { kind: ChapterKind::Peak, minutes: 60, track_ids: vec!["a".into()] }], styles: vec![("a>b".into(), mix::Style::Blend)] }],
            gigs: vec![Gig { id: "g1".into(), name: "Friday".into(), venue: "Club".into(), date: "2026-12-31".into(), start: "23:00".into(), slot_minutes: 120, set_ids: vec!["s1".into()] }],
            crates: vec![SmartCrate { id: "c1".into(), name: "Deep".into(), ..Default::default() }],
        };
        save(&stick_file(&dir), &p).unwrap();
        assert_eq!(load(&stick_file(&dir)), Some(p));
        let _ = std::fs::remove_dir_all(dir);
    }
}
