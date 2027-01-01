//! Commands for mix points, set planning, gigs and crates.

use std::path::{Path, PathBuf};

use deckprep_core::model::{Playlist, TrackItem};
use deckprep_core::planner::{self, Chapter, Pick, Planner, SmartCrate};
use deckprep_core::{analyze, mix, share};
use serde::Serialize;
use tauri::{AppHandle, Manager, State};

use crate::{settings, AppState};

/// One track's shape for mixing, from its cached 3-band waveform (or the plain one).
fn profile_of(t: &TrackItem, cache: &Path) -> Option<mix::Profile> {
    let a = t.analysis.as_ref()?;
    let bpm = t.proposed.bpm.unwrap_or(a.bpm);
    let waves = analyze::load_waves(&analyze::waves_cache_path(cache, Path::new(&t.path)));
    let bands = match waves {
        Some(w) if !w.bands.is_empty() => w.bands,
        // Older caches only have the one-colour detail: its height stands in for every band.
        Some(w) => w.detail.iter().flat_map(|b| {
            let h = (b & 0x1f) * 8;
            [h, h, h]
        }).collect(),
        None => return Some(mix::Profile { bpm, grid_start: a.grid_start, duration: a.duration, ..Default::default() }),
    };
    Some(mix::Profile::from_bands(bpm, a.grid_start, a.duration, &bands))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Handover {
    pub from: String,
    pub to: String,
    /// The style Deckprep would pick for this pair.
    pub suggested: mix::Style,
    pub transition: mix::Transition,
}

/// How to mix each track of `ids` into the next. `styles` holds the choices made, by
/// "fromId>toId"; other pairs get the suggested style. Pairs without an analysis are left out.
#[tauri::command]
pub async fn mix_points(app: AppHandle, ids: Vec<String>, styles: Vec<(String, mix::Style)>, double_drop: bool) -> Result<Vec<Handover>, String> {
    let tracks: Vec<TrackItem> = {
        let state = app.state::<AppState>();
        let lib = state.library.lock().unwrap();
        ids.iter().filter_map(|id| lib.tracks.iter().find(|t| &t.id == id).cloned()).collect()
    };
    tauri::async_runtime::spawn_blocking(move || {
        let cache = settings::cache_dir();
        let profiles: Vec<Option<mix::Profile>> = tracks.iter().map(|t| profile_of(t, &cache)).collect();
        let mut out = vec![];
        for i in 1..tracks.len() {
            let (Some(a), Some(b)) = (&profiles[i - 1], &profiles[i]) else { continue };
            let (ta, tb) = (&tracks[i - 1], &tracks[i]);
            let suggested = mix::suggest(a, b, &ta.proposed.key, &tb.proposed.key);
            let key = format!("{}>{}", ta.id, tb.id);
            let style = styles.iter().find(|(k, _)| *k == key).map(|(_, s)| *s).unwrap_or(suggested);
            let transition = mix::plan(a, b, &ta.proposed.key, &tb.proposed.key, style, double_drop);
            out.push(Handover { from: ta.id.clone(), to: tb.id.clone(), suggested, transition });
        }
        Ok(out)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn get_planner(state: State<AppState>) -> Planner {
    state.library.lock().unwrap().planner.clone()
}

/// Keeps the planner and saves it in the app's cache. It goes onto the stick with Apply.
#[tauri::command]
pub fn save_planner(state: State<AppState>, planner: Planner) -> Result<(), String> {
    let mut lib = state.library.lock().unwrap();
    let root = lib.root.clone().ok_or("Open a stick or folder first")?;
    planner::save(&planner::cache_file(&settings::cache_dir(), &root), &planner).map_err(|e| e.to_string())?;
    lib.planner = planner;
    Ok(())
}

/// Fills the chapters with tracks from the library (or only `from`, a playlist's or crate's
/// ids), keeping the tracks already in them.
#[tauri::command]
pub fn plan_chapters(state: State<AppState>, mut chapters: Vec<Chapter>, from: Option<Vec<String>>) -> Vec<Chapter> {
    let lib = state.library.lock().unwrap();
    let pool: Vec<Pick> = lib
        .tracks
        .iter()
        .filter(|t| !t.sample && from.as_ref().map_or(true, |ids| ids.contains(&t.id)))
        .filter_map(Pick::of)
        .collect();
    planner::plan(&pool, &mut chapters);
    chapters
}

/// How many days ago a file was added (by its creation or, failing that, modification date).
pub(crate) fn age_days(path: &str) -> Option<u32> {
    let m = std::fs::metadata(path).ok()?;
    let t = m.created().or_else(|_| m.modified()).ok()?;
    Some((std::time::SystemTime::now().duration_since(t).ok()?.as_secs() / 86_400) as u32)
}

/// The tracks of a smart crate as it is now.
pub(crate) fn crate_ids(c: &SmartCrate, tracks: &[TrackItem]) -> Vec<String> {
    tracks.iter().filter(|t| planner::matches(c, t, if c.added_days > 0 { age_days(&t.path) } else { None })).map(|t| t.id.clone()).collect()
}

#[tauri::command]
pub fn crate_tracks(state: State<AppState>, filter: SmartCrate) -> Vec<String> {
    crate_ids(&filter, &state.library.lock().unwrap().tracks)
}

/// A playlist in the sidebar that goes onto the stick with Apply (a gig crate).
#[tauri::command]
pub fn make_playlist(state: State<AppState>, id: String, name: String, ids: Vec<String>) -> Playlist {
    let mut lib = state.library.lock().unwrap();
    let pl = Playlist { id: format!("gig:{id}"), name, source: "gig".into(), url: None, track_ids: ids, missing: vec![] };
    // Remade: replaces the earlier crate, and the copy of it a previous Apply put on the stick.
    lib.playlists.retain(|p| p.id != pl.id && !(p.source == "stick" && p.name == pl.name));
    lib.playlists.push(pl.clone());
    pl
}

/// Writes a crate for another DJ app: "rekordbox" (an XML file), "traktor" (an NML file)
/// or "serato" (`path` is the `_Serato_` folder). Returns the file written.
#[tauri::command]
pub fn export_crate(state: State<AppState>, name: String, ids: Vec<String>, format: String, path: String) -> Result<String, String> {
    let lib = state.library.lock().unwrap();
    let tracks: Vec<&TrackItem> = ids.iter().filter_map(|id| lib.tracks.iter().find(|t| &t.id == id)).collect();
    if tracks.is_empty() {
        return Err("This crate has no tracks.".into());
    }
    let path = PathBuf::from(path);
    let (file, bytes) = match format.as_str() {
        "rekordbox" => (path, share::rekordbox_xml(&name, &tracks).into_bytes()),
        "traktor" => (path, share::traktor_nml(&name, &tracks).into_bytes()),
        "serato" => {
            let serato = if path.file_name().is_some_and(|n| n == "_Serato_") { path } else { path.join("_Serato_") };
            let root = deckprep_core::import::serato::volume_root(&serato);
            (share::serato_crate_path(&serato, &name), share::serato_crate(&tracks, &root))
        }
        _ => return Err(format!("Unknown format {format}")),
    };
    if let Some(d) = file.parent() {
        std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    std::fs::write(&file, bytes).map_err(|e| format!("Couldn't write {}: {e}", file.display()))?;
    Ok(file.to_string_lossy().to_string())
}
