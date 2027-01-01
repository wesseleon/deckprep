//! Linked sticks: two sticks that keep each other up to date. When both are plugged in,
//! `sync` makes them match: music added to either is copied to the other, a file changed on
//! one replaces the older copy, a file removed from one is moved aside on the other (never
//! deleted), and playlists, sets, gigs and crates are merged. Each stick then needs an
//! Apply to write its own rekordbox and Engine DJ library; the playlists wait for it in
//! PIONEER/DECKPREP/synced.json.
//!
//! What was on both sticks at the last sync is kept on each (PIONEER/DECKPREP/sync-<other>.json),
//! so a file missing on one side can be told apart: removed there, or new on the other.

use crate::model::Playlist;
use crate::planner::{self, Planner};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// A stick's own id, made when it's first linked. Names change and repeat; this doesn't.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StickId {
    pub id: String,
}

fn dir(root: &Path) -> PathBuf {
    root.join("PIONEER/DECKPREP")
}

pub fn id_file(root: &Path) -> PathBuf {
    dir(root).join("stick.json")
}

/// The stick's id, if it has one.
pub fn read_id(root: &Path) -> Option<String> {
    let s: StickId = serde_json::from_slice(&std::fs::read(id_file(root)).ok()?).ok()?;
    Some(s.id)
}

/// The stick's id, made and saved on it if it has none yet.
pub fn ensure_id(root: &Path) -> std::io::Result<String> {
    if let Some(id) = read_id(root) {
        return Ok(id);
    }
    let id = uuid::Uuid::new_v4().to_string();
    write_json(&id_file(root), &StickId { id: id.clone() })?;
    Ok(id)
}

fn write_json<T: Serialize>(path: &Path, v: &T) -> std::io::Result<()> {
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d)?;
    }
    let tmp = path.with_extension("json.deckprep-tmp");
    std::fs::write(&tmp, serde_json::to_vec_pretty(v).unwrap_or_default())?;
    std::fs::rename(tmp, path)
}

/// A file as the last sync left it: size and modified time (whole seconds).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stamp {
    pub size: u64,
    pub modified: u64,
}

/// FAT and exFAT keep times to 2 seconds; a copy can land a second off.
fn same(a: Stamp, b: Stamp) -> bool {
    a.size == b.size && a.modified.abs_diff(b.modified) <= 2
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Manifest {
    files: BTreeMap<String, Stamp>,
    /// The playlists each side had, by name, with their tracks: to tell removed from added.
    playlists: BTreeMap<String, Vec<String>>,
}

fn manifest_file(root: &Path, other: &str) -> PathBuf {
    dir(root).join(format!("sync-{other}.json"))
}

/// Where a stick's playlists from the other stick wait for the next Apply.
pub fn synced_file(root: &Path) -> PathBuf {
    dir(root).join("synced.json")
}

/// A stick's playlists from its rekordbox library, tracks by path from the root, plus any
/// still waiting from an earlier sync (those win: they're newer than the last Apply).
pub fn stick_playlists(root: &Path) -> Vec<Playlist> {
    let mut out: Vec<Playlist> = vec![];
    if let Some(e) = crate::scan::read_existing(root) {
        let path_of: BTreeMap<u32, String> = e.tracks.iter().map(|t| (t.id, t.file_path.trim_start_matches('/').to_string())).collect();
        for n in e.nodes.iter().filter(|n| !n.is_folder && n.name != crate::export::SAMPLES) {
            let ids = e.entries.iter().find(|(p, _)| *p == n.id).map(|(_, ts)| ts.iter().filter_map(|t| path_of.get(t).cloned()).collect()).unwrap_or_default();
            out.push(Playlist { id: format!("stick:{}", n.id), name: n.name.clone(), source: "stick".into(), url: None, track_ids: ids, missing: vec![] });
        }
    }
    for w in waiting(root) {
        out.retain(|p| p.name != w.name);
        out.push(w);
    }
    out
}

/// Playlists a sync brought that the stick's library doesn't have yet.
pub fn waiting(root: &Path) -> Vec<Playlist> {
    std::fs::read(synced_file(root)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

/// The music on a stick, by path from its root ("Groovy/track.mp3", with forward slashes).
pub fn music_files(root: &Path) -> BTreeMap<String, Stamp> {
    let mut out = BTreeMap::new();
    let mut todo = vec![root.to_path_buf()];
    while let Some(d) = todo.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else { continue };
        for e in rd.flatten() {
            let p = e.path();
            let name = e.file_name().to_string_lossy().to_string();
            if crate::scan::skipped(&name) || name == "Engine Library" {
                continue;
            }
            let Ok(md) = e.metadata() else { continue };
            if md.is_dir() {
                todo.push(p);
            } else if crate::scan::is_audio(&p) {
                if let Ok(rel) = p.strip_prefix(root) {
                    let rel = rel.to_string_lossy().replace('\\', "/");
                    out.insert(rel, stamp(&md));
                }
            }
        }
    }
    out
}

fn stamp(md: &std::fs::Metadata) -> Stamp {
    Stamp { size: md.len(), modified: md.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0) }
}

/// One step of a sync.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum Step {
    /// Copy `path` from side `from` (0 = a, 1 = b) to the other side.
    Copy { path: String, from: u8, replaces: bool },
    /// `path` was removed on side `from`: move the other side's copy aside.
    Remove { path: String, from: u8 },
}

/// What a sync will do, worked out before anything is written.
#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Plan {
    pub steps: Vec<Step>,
    /// Bytes to copy to each side.
    pub bytes: [u64; 2],
    /// Changed on both sides since the last sync: the newer copy wins, these are named.
    pub conflicts: Vec<String>,
}

fn plan_files(a: &BTreeMap<String, Stamp>, b: &BTreeMap<String, Stamp>, last: &BTreeMap<String, Stamp>) -> Plan {
    let mut plan = Plan::default();
    let paths: BTreeSet<&String> = a.keys().chain(b.keys()).chain(last.keys()).collect();
    for p in paths {
        let (x, y, was) = (a.get(p).copied(), b.get(p).copied(), last.get(p).copied());
        let changed = |s: Stamp| was.map_or(true, |w| !same(s, w));
        let copy = |plan: &mut Plan, from: u8, s: Stamp, replaces: bool| {
            plan.bytes[1 - from as usize] += s.size;
            plan.steps.push(Step::Copy { path: p.clone(), from, replaces });
        };
        match (x, y) {
            (Some(x), Some(y)) if same(x, y) => {}
            (Some(x), Some(y)) => {
                let (cx, cy) = (changed(x), changed(y));
                if cx && cy {
                    plan.conflicts.push(p.clone());
                }
                // Only one side changed: it wins. Both (or no history): the newer one.
                let from = if cx && !cy { 0 } else if cy && !cx { 1 } else if x.modified >= y.modified { 0 } else { 1 };
                copy(&mut plan, from, if from == 0 { x } else { y }, true);
            }
            // On one side only: new there, or removed from the other since the last sync.
            (Some(x), None) => {
                if was.is_some() && !changed(x) {
                    plan.steps.push(Step::Remove { path: p.clone(), from: 1 });
                } else {
                    copy(&mut plan, 0, x, false);
                }
            }
            (None, Some(y)) => {
                if was.is_some() && !changed(y) {
                    plan.steps.push(Step::Remove { path: p.clone(), from: 0 });
                } else {
                    copy(&mut plan, 1, y, false);
                }
            }
            (None, None) => {}
        }
    }
    plan
}

/// What a sync will do for these two sticks.
pub fn plan(a: &Path, b: &Path) -> std::io::Result<Plan> {
    let (ida, idb) = (ensure_id(a)?, ensure_id(b)?);
    let last = last_files(a, b, &ida, &idb);
    Ok(plan_files(&music_files(a), &music_files(b), &last))
}

/// The files both had after the last sync: each side keeps a copy; if they differ (one side's
/// write failed), what both agree on.
fn last_files(a: &Path, b: &Path, ida: &str, idb: &str) -> BTreeMap<String, Stamp> {
    let la = load_manifest(a, idb).files;
    let lb = load_manifest(b, ida).files;
    la.into_iter().filter(|(k, v)| lb.get(k).is_some_and(|w| same(*v, *w))).collect()
}

fn load_manifest(root: &Path, other: &str) -> Manifest {
    std::fs::read(manifest_file(root, other)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    pub done: usize,
    pub total: usize,
    pub current: String,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    /// Files copied to a and to b.
    pub copied: [usize; 2],
    /// Files moved aside on a and on b.
    pub removed: [usize; 2],
    /// Playlists that wait for Apply on a and on b.
    pub playlists: [usize; 2],
    /// Sets, gigs and crates after the merge.
    pub planned: usize,
    pub conflicts: Vec<String>,
    pub errors: Vec<(String, String)>,
}

/// Makes the two sticks match. `playlists` are each stick's playlists as the app knows them
/// (tracks by path from the root). Nothing is deleted: removed files go to
/// PIONEER/DECKPREP/Removed on the stick that still had them.
pub fn sync(a: &Path, b: &Path, playlists: [&[Playlist]; 2], progress: &dyn Fn(Progress)) -> std::io::Result<Report> {
    let roots = [a, b];
    let (ida, idb) = (ensure_id(a)?, ensure_id(b)?);
    let last = last_files(a, b, &ida, &idb);
    let plan = plan_files(&music_files(a), &music_files(b), &last);
    let mut report = Report { conflicts: plan.conflicts.clone(), ..Default::default() };
    let total = plan.steps.len();
    let stamp_dir = chrono_like_stamp();
    for (n, step) in plan.steps.iter().enumerate() {
        match step {
            Step::Copy { path, from, .. } => {
                progress(Progress { done: n, total, current: path.clone() });
                let (src, dst) = (roots[*from as usize].join(path), roots[1 - *from as usize].join(path));
                match copy_file(&src, &dst) {
                    Ok(()) => report.copied[1 - *from as usize] += 1,
                    Err(e) => report.errors.push((path.clone(), e.to_string())),
                }
            }
            Step::Remove { path, from } => {
                let on = 1 - *from as usize;
                let src = roots[on].join(path);
                let dst = dir(roots[on]).join("Removed").join(&stamp_dir).join(path);
                let moved = dst.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|_| std::fs::rename(&src, &dst));
                match moved {
                    Ok(()) => report.removed[on] += 1,
                    Err(e) => report.errors.push((path.clone(), e.to_string())),
                }
            }
        }
    }
    progress(Progress { done: total, total, current: String::new() });

    // What both have now, for next time (files that failed stay out, so they're tried again).
    let (fa, fb) = (music_files(a), music_files(b));
    let both: BTreeMap<String, Stamp> = fa.iter().filter(|(k, v)| fb.get(*k).is_some_and(|w| same(**v, *w))).map(|(k, v)| (k.clone(), *v)).collect();

    // Playlists: each side gets the other's, merged by name.
    let last_pl = load_manifest(a, &idb).playlists;
    let merged = merge_playlists(playlists[0], playlists[1], &last_pl);
    for side in 0..2 {
        let mine: BTreeMap<&str, &Vec<String>> = playlists[side].iter().map(|p| (p.name.as_str(), &p.track_ids)).collect();
        let waiting: Vec<Playlist> = merged
            .iter()
            .filter(|(name, ids)| mine.get(name.as_str()).map_or(true, |m| *m != *ids))
            .map(|(name, ids)| Playlist { id: format!("synced:{name}"), name: name.clone(), source: "synced".into(), url: None, track_ids: ids.clone(), missing: vec![] })
            .collect();
        report.playlists[side] = waiting.len();
        if waiting.is_empty() {
            let _ = std::fs::remove_file(synced_file(roots[side]));
        } else {
            write_json(&synced_file(roots[side]), &waiting)?;
        }
    }

    // Sets, gigs and crates: the union, by id; the same id on both keeps the newer file's.
    let (pa, pb) = (planner::load(&planner::stick_file(a)), planner::load(&planner::stick_file(b)));
    let newer_a = modified(&planner::stick_file(a)) >= modified(&planner::stick_file(b));
    let joined = merge_planner(pa.unwrap_or_default(), pb.unwrap_or_default(), newer_a);
    report.planned = joined.sets.len() + joined.gigs.len() + joined.crates.len();
    if report.planned > 0 {
        planner::save(&planner::stick_file(a), &joined)?;
        planner::save(&planner::stick_file(b), &joined)?;
    }

    let m = Manifest { files: both, playlists: merged };
    write_json(&manifest_file(a, &idb), &m)?;
    write_json(&manifest_file(b, &ida), &m)?;
    Ok(report)
}

fn modified(p: &Path) -> SystemTime {
    std::fs::metadata(p).and_then(|m| m.modified()).unwrap_or(UNIX_EPOCH)
}

/// A folder name for this sync's removed files, sortable: seconds since 1970.
fn chrono_like_stamp() -> String {
    format!("sync-{}", SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or(Duration::ZERO).as_secs())
}

/// Copies through a temporary file and keeps the modified time, so the next sync sees them equal.
fn copy_file(src: &Path, dst: &Path) -> std::io::Result<()> {
    if let Some(d) = dst.parent() {
        std::fs::create_dir_all(d)?;
    }
    let tmp = dst.with_file_name(format!(".{}.deckprep-tmp", dst.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()));
    std::fs::copy(src, &tmp)?;
    if let Ok(t) = std::fs::metadata(src).and_then(|m| m.modified()) {
        let _ = std::fs::File::options().write(true).open(&tmp).and_then(|f| f.set_modified(t));
    }
    std::fs::rename(&tmp, dst).inspect_err(|_| {
        let _ = std::fs::remove_file(&tmp);
    })
}

/// Playlists by name. On one side only: new there (kept), unless it was there at the last
/// sync (removed on the other: dropped). On both: the tracks each side added since the last
/// sync are added, and those either removed are left out; order follows side a, then b's new.
fn merge_playlists(a: &[Playlist], b: &[Playlist], last: &BTreeMap<String, Vec<String>>) -> BTreeMap<String, Vec<String>> {
    let by = |ps: &[Playlist]| -> BTreeMap<String, Vec<String>> { ps.iter().filter(|p| p.source != "folder").map(|p| (p.name.clone(), p.track_ids.clone())).collect() };
    let (ma, mb) = (by(a), by(b));
    let names: BTreeSet<&String> = ma.keys().chain(mb.keys()).collect();
    let mut out = BTreeMap::new();
    for name in names {
        let was = last.get(name);
        let ids = match (ma.get(name), mb.get(name)) {
            (Some(x), Some(y)) => {
                let was: BTreeSet<&String> = was.map(|w| w.iter().collect()).unwrap_or_default();
                let (sx, sy): (BTreeSet<&String>, BTreeSet<&String>) = (x.iter().collect(), y.iter().collect());
                // Removed on a side: it was there last time and that side no longer has it.
                let gone = |id: &String| was.contains(id) && (!sx.contains(id) || !sy.contains(id));
                let mut v: Vec<String> = x.iter().filter(|id| !gone(id)).cloned().collect();
                v.extend(y.iter().filter(|id| !sx.contains(id) && !gone(id)).cloned());
                v
            }
            (Some(x), None) | (None, Some(x)) => {
                if was.is_some() {
                    continue;
                }
                x.clone()
            }
            (None, None) => continue,
        };
        out.insert(name.clone(), ids);
    }
    out
}

fn merge_planner(a: Planner, b: Planner, newer_a: bool) -> Planner {
    fn join<T: Clone>(a: Vec<T>, b: Vec<T>, id: fn(&T) -> &str, newer_a: bool) -> Vec<T> {
        let (first, second) = if newer_a { (a, b) } else { (b, a) };
        let mut out = first.clone();
        for x in second {
            if !first.iter().any(|y| id(y) == id(&x)) {
                out.push(x);
            }
        }
        out
    }
    Planner {
        sets: join(a.sets, b.sets, |s| &s.id, newer_a),
        gigs: join(a.gigs, b.gigs, |g| &g.id, newer_a),
        crates: join(a.crates, b.crates, |c| &c.id, newer_a),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn put(root: &Path, rel: &str, body: &[u8]) {
        let p = root.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, body).unwrap();
    }
    fn pl(name: &str, ids: &[&str]) -> Playlist {
        Playlist { id: name.into(), name: name.into(), source: "stick".into(), url: None, track_ids: ids.iter().map(|s| s.to_string()).collect(), missing: vec![] }
    }

    #[test]
    fn two_sticks_end_up_the_same() {
        let t = crate::testutil::dir("sync-both");
        let (a, b) = (t.join("A"), t.join("B"));
        put(&a, "House/one.mp3", b"one");
        put(&b, "Techno/two.mp3", b"two");
        put(&a, "PIONEER/rekordbox/export.pdb", b"not music");
        let r = sync(&a, &b, [&[pl("Warm", &["House/one.mp3"])], &[]], &|_| {}).unwrap();
        assert_eq!(r.copied, [1, 1]);
        assert!(a.join("Techno/two.mp3").is_file() && b.join("House/one.mp3").is_file());
        assert!(!b.join("PIONEER/rekordbox/export.pdb").exists(), "the library isn't copied, each stick writes its own");
        // B gets A's playlist to write at its next Apply; A already has it.
        assert_eq!(r.playlists, [0, 1]);
        let waiting: Vec<Playlist> = serde_json::from_slice(&std::fs::read(synced_file(&b)).unwrap()).unwrap();
        assert_eq!(waiting[0].track_ids, vec!["House/one.mp3"]);

        // Nothing changed: nothing to do.
        assert!(plan(&a, &b).unwrap().steps.is_empty());

        // Removed on B: moved aside on A, not copied back.
        std::fs::remove_file(b.join("House/one.mp3")).unwrap();
        let p = plan(&a, &b).unwrap();
        assert_eq!(p.steps, vec![Step::Remove { path: "House/one.mp3".into(), from: 1 }]);
        let r = sync(&a, &b, [&[], &[]], &|_| {}).unwrap();
        assert_eq!(r.removed, [1, 0]);
        assert!(!a.join("House/one.mp3").exists());
        assert!(std::fs::read_dir(a.join("PIONEER/DECKPREP/Removed")).unwrap().next().is_some(), "kept, not deleted");
    }

    #[test]
    fn the_changed_copy_wins() {
        let t = crate::testutil::dir("sync-changed");
        let (a, b) = (t.join("A"), t.join("B"));
        put(&a, "x.mp3", b"first");
        sync(&a, &b, [&[], &[]], &|_| {}).unwrap();
        // Retagged on B (a bigger file now): it replaces A's.
        put(&b, "x.mp3", b"first, with new tags");
        let p = plan(&a, &b).unwrap();
        assert_eq!(p.steps, vec![Step::Copy { path: "x.mp3".into(), from: 1, replaces: true }]);
        assert!(p.conflicts.is_empty());
        sync(&a, &b, [&[], &[]], &|_| {}).unwrap();
        assert_eq!(std::fs::read(a.join("x.mp3")).unwrap(), b"first, with new tags");
    }

    #[test]
    fn playlists_merge_both_ways() {
        let last: BTreeMap<String, Vec<String>> = [("Warm".to_string(), vec!["1".to_string(), "2".to_string()]), ("Old".to_string(), vec!["1".to_string()])].into();
        // A added 3 and dropped 2; B added 4. "Old" was removed on B. "New" is new on B.
        let a = [pl("Warm", &["1", "3"]), pl("Old", &["1"])];
        let b = [pl("Warm", &["1", "2", "4"]), pl("New", &["4"])];
        let m = merge_playlists(&a, &b, &last);
        assert_eq!(m["Warm"], vec!["1", "3", "4"]);
        assert!(!m.contains_key("Old"));
        assert_eq!(m["New"], vec!["4"]);
    }
}
