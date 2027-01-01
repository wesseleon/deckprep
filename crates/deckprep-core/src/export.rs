//! Applies the reviewed changes: copies files (when exporting elsewhere),
//! writes tags and covers into them, builds analysis files for tracks that
//! need them, and writes the stick's library (export.pdb) with playlists.
//!
//! Tracks rekordbox already analysed keep its analysis files untouched
//! (cues, phrases, 3-band waveforms and all), unless their BPM was edited.

use crate::keys::Notation;
use crate::model::{Playlist, Status, TrackItem};
use crate::{analyze, artwork, convert, scan};
use cdj_export::{anlz, pdb};
use rayon::prelude::*;
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum Layout {
    /// Same folders as the source.
    #[default]
    KeepFolders,
    /// /Contents/Artist/Album/file, as rekordbox lays a stick out.
    ArtistAlbum,
    /// /Contents/ + the folder pattern, e.g. "{genre}/{artist}".
    Custom,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Options {
    /// Where the export goes. None = in place, on the library that was opened.
    pub destination: Option<PathBuf>,
    pub layout: Layout,
    pub write_tags: bool,
    pub embed_artwork: bool,
    pub key_notation: Notation,
    /// One playlist per top-level folder.
    pub folder_playlists: bool,
    /// Move a stale exportLibrary.db (OneLibrary) into the backup, so players
    /// read the export.pdb this app wrote rather than an out-of-date copy.
    pub retire_one_library: bool,
    /// Also write an Engine DJ library, for Denon and Numark players.
    pub engine_library: bool,
    pub analysis: analyze::Options,
    /// One output format for every file.
    pub convert: convert::Options,
    /// Rename files after their tags, with `file_pattern`.
    pub rename: bool,
    /// E.g. "{artist} - {title}". See `render_pattern` for the fields.
    pub file_pattern: String,
    /// For `Layout::Custom`, e.g. "{genre}/{artist}".
    pub folder_pattern: String,
}

pub const DEFAULT_FILE_PATTERN: &str = "{artist} - {title}";
pub const DEFAULT_FOLDER_PATTERN: &str = "{genre}/{artist}";

/// Fills a naming pattern from a track's tags. Fields: {artist} {title} {album} {albumArtist}
/// {genre} {label} {remixer} {year} {track} {bpm} {key}. Separators around an empty field go too,
/// so "{artist} - {title} [{key}]" with no key gives "Artist - Title".
pub fn render_pattern(pattern: &str, t: &crate::model::Tags) -> String {
    let pattern = normalize_pattern(pattern);
    let pattern = pattern.as_str();
    let num = |n: Option<u32>, w: usize| n.filter(|n| *n > 0).map(|n| format!("{n:0w$}")).unwrap_or_default();
    let field = |name: &str| -> String {
        match name {
            "artist" => t.artist.clone(),
            "title" => t.title.clone(),
            "album" => t.album.clone(),
            "albumArtist" => if t.album_artist.is_empty() { t.artist.clone() } else { t.album_artist.clone() },
            "genre" => t.genre.clone(),
            "label" => t.label.clone(),
            "remixer" => t.remixer.clone(),
            "year" => num(t.year.map(u32::from), 0),
            "track" => num(t.track_number, 2),
            "bpm" => t.bpm.map(|b| format!("{}", b.round() as i64)).unwrap_or_default(),
            "key" => t.key.clone(),
            _ => String::new(),
        }
    };
    let mut out = String::new();
    let mut rest = pattern;
    while let Some(a) = rest.find('{') {
        out.push_str(&rest[..a]);
        match rest[a..].find('}') {
            Some(b) => {
                let v = field(&rest[a + 1..a + b]);
                // Mark empty fields so their brackets and separators can be dropped below.
                out.push_str(if v.is_empty() { "\u{1}" } else { &v });
                rest = &rest[a + b + 1..];
            }
            None => {
                out.push_str(&rest[a..]);
                rest = "";
            }
        }
    }
    out.push_str(rest);
    for (open, close) in [("(", ")"), ("[", "]")] {
        out = out.replace(&format!("{open}\u{1}{close}"), "");
    }
    let parts: Vec<String> = out.split('/').map(|seg| {
        let mut seg = seg.to_string();
        for sep in [" - ", " – ", " _ ", "_", " "] {
            seg = seg.replace(&format!("\u{1}{sep}"), "").replace(&format!("{sep}\u{1}"), "");
        }
        seg.replace('\u{1}', "").split_whitespace().collect::<Vec<_>>().join(" ")
    }).collect();
    parts.join("/")
}

/// Reads the placeholder styles of other taggers as Deckprep's: "%artist%",
/// "%{artist}", "${artist}", and a field left open ("%{artist" at the end),
/// so none of them ends up in a file name as typed.
pub fn normalize_pattern(pattern: &str) -> String {
    let braced = regex::Regex::new(r"[%$]?\{\s*([A-Za-z]+)\s*(?:\}|$)").unwrap();
    let percent = regex::Regex::new(r"%([A-Za-z]+)%").unwrap();
    let out = braced.replace_all(pattern, "{$1}");
    let out = percent.replace_all(&out, "{$1}");
    // A brace that opens no field name.
    let stray = regex::Regex::new(r"\{[^A-Za-z}]*(\}|$)|[%$]\{").unwrap();
    stray.replace_all(&out, "").to_string()
}

/// Field names a pattern can use, in the case they're written.
pub const PATTERN_FIELDS: [&str; 11] = ["artist", "title", "album", "albumArtist", "genre", "label", "remixer", "year", "track", "bpm", "key"];

/// What's wrong with a naming pattern, if anything: fields it doesn't know.
pub fn check_pattern(pattern: &str) -> Result<(), String> {
    let field = regex::Regex::new(r"\{([^}]*)\}").unwrap();
    let unknown: Vec<String> = field
        .captures_iter(&normalize_pattern(pattern))
        .map(|c| c[1].to_string())
        .filter(|f| !PATTERN_FIELDS.iter().any(|k| k.eq_ignore_ascii_case(f)))
        .collect();
    if unknown.is_empty() { Ok(()) } else { Err(format!("Unknown fields: {}", unknown.join(", "))) }
}

impl Default for Options {
    fn default() -> Self {
        Options {
            destination: None,
            layout: Layout::KeepFolders,
            write_tags: true,
            embed_artwork: true,
            key_notation: Notation::Camelot,
            folder_playlists: true,
            retire_one_library: true,
            engine_library: false,
            analysis: analyze::Options::default(),
            convert: convert::Options::default(),
            rename: false,
            file_pattern: DEFAULT_FILE_PATTERN.into(),
            folder_pattern: DEFAULT_FOLDER_PATTERN.into(),
        }
    }
}

#[derive(Debug, Clone, Default, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    pub tracks: usize,
    pub analysed: usize,
    pub tags_written: usize,
    pub copied: usize,
    pub converted: usize,
    pub playlists: usize,
    /// Tracks in the Engine DJ library, when one was written.
    pub engine_tracks: Option<usize>,
    pub errors: Vec<(String, String)>,
    /// Tracks that were exported, with a step left out and why (tags that
    /// couldn't be written, for one).
    pub notes: Vec<(String, String)>,
    pub backup: Option<String>,
    pub destination: String,
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    pub stage: String,
    pub done: usize,
    pub total: usize,
    pub current: String,
}

/// A FAT32-safe file or folder name.
pub fn safe_name(s: &str) -> String {
    let t: String = s.chars().map(|c| if "\\/:*?\"<>|".contains(c) || c.is_control() { '_' } else { c }).collect();
    let t: String = t.trim().trim_end_matches(['.', ' ']).chars().take(120).collect();
    if t.is_empty() { "Unknown".into() } else { t }
}

/// Notes on each track what the output-format setting will turn it into.
pub fn mark_conversions(tracks: &mut [TrackItem], opts: &convert::Options) {
    for t in tracks {
        t.convert_to = convert::plan(&t.info, opts).map(|x| {
            let fmt = x.extension().to_uppercase();
            if x.format == convert::Format::Mp3 { fmt } else { format!("{fmt} {}-bit {} kHz", x.bit_depth, x.sample_rate as f64 / 1000.0) }
        });
    }
}

/// Where the file goes on the stick, with the extension it will have.
pub fn dest_stick_path(t: &TrackItem, opts: &Options, in_place: bool) -> String {
    let p = dest_stick_path_as_is(t, opts, in_place);
    let ext = match convert::plan(&t.info, &opts.convert) {
        Some(target) => Some(target.extension().to_string()),
        None => t.fix_extension.clone(),
    };
    match ext {
        Some(ext) => Path::new(&p).with_extension(ext).to_string_lossy().replace('\\', "/"),
        None => p,
    }
}

fn dest_stick_path_as_is(t: &TrackItem, opts: &Options, in_place: bool) -> String {
    let file = file_name_for(t, opts);
    if in_place || opts.layout == Layout::KeepFolders {
        if !opts.rename {
            return t.stick_path.clone();
        }
        let parent = t.stick_path.rsplit_once('/').map(|(p, _)| p).unwrap_or("");
        return format!("{parent}/{file}");
    }
    if opts.layout == Layout::Custom {
        let folders = render_pattern(&opts.folder_pattern, &t.proposed);
        let folders: Vec<String> = folders.split('/').filter(|p| !p.trim().is_empty()).map(safe_name).collect();
        return if folders.is_empty() { format!("/Contents/{file}") } else { format!("/Contents/{}/{file}", folders.join("/")) };
    }
    let artist = if !t.proposed.album_artist.is_empty() { &t.proposed.album_artist } else { &t.proposed.artist };
    let album = if t.proposed.album.is_empty() { "Unknown Album" } else { &t.proposed.album };
    format!("/Contents/{}/{}/{}", safe_name(if artist.is_empty() { "Unknown Artist" } else { artist }), safe_name(album), file)
}

/// The file's name on the stick: renamed after its tags when asked, else as it is.
pub fn file_name_for(t: &TrackItem, opts: &Options) -> String {
    if opts.rename && !opts.file_pattern.trim().is_empty() && !t.proposed.title.is_empty() {
        let name = render_pattern(&opts.file_pattern, &t.proposed).replace('/', "-");
        if !name.trim().is_empty() {
            let ext = Path::new(&t.file_name).extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
            return format!("{}{ext}", safe_name(&name));
        }
    }
    safe_name(&t.file_name)
}

fn today() -> String {
    chrono::Local::now().format("%Y-%m-%d").to_string()
}

/// Name → id table that hands out ids in first-seen order.
#[derive(Default)]
struct Names {
    ids: HashMap<String, u32>,
    rows: Vec<(u32, String)>,
}

impl Names {
    fn id(&mut self, name: &str) -> u32 {
        let name = name.trim();
        if name.is_empty() {
            return 0;
        }
        if let Some(i) = self.ids.get(name) {
            return *i;
        }
        let i = self.rows.len() as u32 + 1;
        self.ids.insert(name.to_string(), i);
        self.rows.push((i, name.to_string()));
        i
    }
}

/// The result of preparing one track's files.
struct Prepared {
    item_id: String,
    stick_path: String,
    size: u64,
    analyze_path: String,
    analysed_now: bool,
    tags_written: bool,
    copied: bool,
    converted: bool,
    duration: f64,
    bpm: f64,
    note: Option<String>,
}

/// Where each track goes, with no two on the same name. Tracks are prepared in
/// parallel: two files whose tags give the same name ("Artist - Title.mp3")
/// would otherwise both be moved there, one over the other. Names are compared
/// without case, as FAT32, exFAT and APFS do. A track that already has the name
/// keeps it; the others get " (2)", " (3)", ….
pub fn plan_stick_paths(tracks: &[TrackItem], opts: &Options, in_place: bool) -> HashMap<String, String> {
    let mut out = HashMap::new();
    let mut taken: std::collections::HashSet<String> = std::collections::HashSet::new();
    let live: Vec<&TrackItem> = tracks.iter().filter(|t| !t.skip).collect();
    let wanted: Vec<(&TrackItem, String)> = live.iter().map(|t| (*t, dest_stick_path(t, opts, in_place))).collect();
    // Tracks staying where they are claim their names first.
    let (stay, rest): (Vec<_>, Vec<_>) = wanted.into_iter().partition(|(t, sp)| sp.eq_ignore_ascii_case(&t.stick_path));
    // Files left out of the export still hold their names on the stick.
    if in_place {
        for t in tracks.iter().filter(|t| t.skip) {
            taken.insert(t.stick_path.to_lowercase());
        }
    }
    for (t, sp) in stay.into_iter().chain(rest) {
        let mut name = sp.clone();
        let mut n = 2;
        while taken.contains(&name.to_lowercase()) {
            let p = Path::new(&sp);
            let stem = p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
            let ext = p.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
            let parent = sp.rsplit_once('/').map(|(a, _)| a).unwrap_or("");
            name = format!("{parent}/{stem} ({n}){ext}");
            n += 1;
        }
        taken.insert(name.to_lowercase());
        out.insert(t.id.clone(), name);
    }
    out
}

/// Do `a` and `b` differ only in letter case (in the file name)?
fn case_only(a: &Path, b: &Path) -> bool {
    a != b && a.parent() == b.parent() && a.file_name().map(|n| n.to_string_lossy().to_lowercase()) == b.file_name().map(|n| n.to_string_lossy().to_lowercase())
}

/// Is `dst` taken by a file other than `src`? On case-insensitive volumes
/// (exFAT, FAT32, APFS and HFS+ as macOS formats them) "Blame The Mono.mp3"
/// exists when asking for "Blame the Mono.mp3": that's the same file.
fn taken_by_other(src: &Path, dst: &Path) -> bool {
    if !dst.exists() {
        return false;
    }
    if !case_only(src, dst) {
        return true;
    }
    // Both names exist: a second file only if the folder lists dst's exact name.
    let name = dst.file_name().map(|n| n.to_os_string());
    std::fs::read_dir(dst.parent().unwrap_or(Path::new(".")))
        .map(|rd| rd.flatten().any(|e| Some(e.file_name()) == name))
        .unwrap_or(false)
}

/// Renames a file, also when only the letter case changes: through a
/// temporary name, as case-insensitive volumes don't always take that in one step.
fn rename(src: &Path, dst: &Path) -> std::io::Result<()> {
    if !case_only(src, dst) {
        return std::fs::rename(src, dst);
    }
    let tmp = src.with_file_name(format!(".deckprep-rename-{}", uuid::Uuid::new_v4()));
    std::fs::rename(src, &tmp)?;
    std::fs::rename(&tmp, dst).inspect_err(|_| {
        let _ = std::fs::rename(&tmp, src);
    })
}

fn copy_file(src: &Path, dst: &Path) -> Result<(), String> {
    std::fs::create_dir_all(dst.parent().unwrap()).map_err(|e| e.to_string())?;
    let tmp = dst.with_extension("deckprep-tmp");
    std::fs::copy(src, &tmp).map_err(|e| format!("Couldn't copy: {e}"))?;
    std::fs::rename(&tmp, dst).map_err(|e| format!("Couldn't copy: {e}"))
}

#[allow(clippy::too_many_arguments)]
fn prepare(
    t: &mut TrackItem,
    src_root: &Path,
    dst_root: &Path,
    in_place: bool,
    opts: &Options,
    cache: &Path,
    old: Option<&pdb::Track>,
    planned: &HashMap<String, String>,
) -> Result<Prepared, String> {
    let sp = planned.get(&t.id).cloned().unwrap_or_else(|| dest_stick_path(t, opts, in_place));
    let dst = dst_root.join(sp.trim_start_matches('/'));
    let src = PathBuf::from(&t.path);
    let mut copied = false;
    let target = convert::plan(&t.info, &opts.convert);
    if let Some(target) = target {
        if dst != src && in_place && taken_by_other(&src, &dst) {
            return Err(format!("Can't convert to {}: a file with that name exists", dst.display()));
        }
        convert::convert(&src, &dst, target, &opts.convert)?;
        if in_place && dst != src {
            // The converted file replaces the original.
            std::fs::remove_file(&src).map_err(|e| format!("Converted, but couldn't remove the original: {e}"))?;
        }
        t.path = if in_place { dst.to_string_lossy().to_string() } else { t.path.clone() };
        if in_place {
            t.stick_path = sp.clone();
        }
        t.fix_extension = None;
        t.convert_to = None;
        // The new file has no tags yet: carry everything over.
        let tags = if opts.write_tags { &t.proposed } else { &t.current };
        let art = if opts.embed_artwork { t.proposed_art.as_ref().or(t.current_art.as_ref()) } else { t.current_art.as_ref() };
        let jpeg = art.map(artwork::for_embedding).transpose()?;
        crate::tags::write(&dst, tags, jpeg.as_deref(), opts.key_notation)?;
        if let Ok(r) = crate::tags::read(&dst) {
            t.info = r.info;
        }
        if target.format == convert::Format::Mp3 {
            // The encoder shifts the audio slightly: analyse the new file.
            t.analysis = None;
        }
    } else if in_place && dst != src {
        // Only the extension changed: rename on the stick.
        // One rename at a time, so the check and the move can't interleave with another track's.
        static RENAMES: Mutex<()> = Mutex::new(());
        let _one = RENAMES.lock().unwrap_or_else(|e| e.into_inner());
        if taken_by_other(&src, &dst) {
            return Err(format!("Can't rename to {}: a file with that name exists", dst.display()));
        }
        rename(&src, &dst).map_err(|e| format!("Couldn't rename: {e}"))?;
        t.path = dst.to_string_lossy().to_string();
        t.stick_path = sp.clone();
        t.fix_extension = None;
    }
    let src = PathBuf::from(&t.path);
    if !in_place && target.is_none() {
        let same = std::fs::metadata(&dst).map(|m| m.len() == t.info.size).unwrap_or(false);
        if !same || t.current != t.proposed || t.proposed_art.is_some() {
            copy_file(&src, &dst)?;
            copied = true;
        }
    }

    // Tags and cover into the file on the stick.
    let tags_changed = t.current != t.proposed;
    let cover = if opts.embed_artwork { t.proposed_art.as_ref() } else { None };
    let mut tags_written = target.is_some();
    let mut note = None;
    if target.is_none() && opts.write_tags && (tags_changed || cover.is_some()) {
        let jpeg = cover.map(artwork::for_embedding).transpose()?;
        // A file whose tags can't be written still goes on the stick, with
        // its new tags in the library: the players show those.
        match crate::tags::write(&dst, &t.proposed, jpeg.as_deref(), opts.key_notation) {
            Ok(()) => tags_written = true,
            Err(e) => note = Some(format!("Tags not written into the file ({e}); the players still show the new ones")),
        }
    }
    let size = std::fs::metadata(&dst).map(|m| m.len()).map_err(|e| e.to_string())?;

    // Analysis files. Keep rekordbox's when the track is ready and its BPM
    // wasn't edited.
    let old_bpm = old.map(|o| o.bpm_x100 as f64 / 100.0);
    let bpm_edited = match (old_bpm, t.proposed.bpm) {
        (Some(a), Some(b)) => (a - b).abs() > 0.005,
        _ => false,
    };
    let keep_existing = t.status == Status::Ready && !bpm_edited && in_place && target.is_none() && t.cues == t.current_cues;
    if keep_existing {
        let o = old.unwrap();
        return Ok(Prepared {
            item_id: t.id.clone(),
            stick_path: sp,
            size,
            analyze_path: o.analyze_path.clone(),
            analysed_now: false,
            tags_written,
            copied,
            converted: false,
            duration: o.duration_sec as f64,
            bpm: t.proposed.bpm.unwrap_or(o.bpm_x100 as f64 / 100.0),
            note,
        });
    }

    // Rekordbox's files from the source, re-pathed, when only the location changed.
    let to_mp3 = target.map(|t| t.format == convert::Format::Mp3).unwrap_or(false);
    let src_anlz = old.filter(|_| t.status == Status::Ready && !bpm_edited && !to_mp3).map(|o| src_root.join(o.analyze_path.trim_start_matches('/')));
    let base = src_anlz.as_ref().and_then(|p| p.parent()).map(anlz::Base::read).unwrap_or_default();
    let mut analysed_now = false;
    let (beats, waves, duration, bpm) = if base.dat.is_some() {
        (vec![], None, old.map(|o| o.duration_sec as f64).unwrap_or(t.info.duration), t.proposed.bpm.unwrap_or(0.0))
    } else {
        // Analyse what ends up on the stick when it was converted.
        let src = if target.is_some() { dst.clone() } else { src.clone() };
        if t.analysis.is_none() {
            t.analysis = Some(analyze::analyze(&src, cache, opts.analysis)?);
            analysed_now = true;
        }
        let a = t.analysis.as_ref().unwrap();
        let bpm = t.proposed.bpm.filter(|b| *b > 0.0).unwrap_or(a.bpm);
        let duration = if a.duration > 0.0 { a.duration } else { t.info.duration };
        // A cache from before the 3-band waveform counts as gone, so the CDJ-3000 gets it too.
        let waves = analyze::load_waves(&analyze::waves_cache_path(cache, &src)).filter(|w| !w.bands.is_empty()).or_else(|| {
            // Cache gone (or the file was analysed elsewhere): decode again.
            analyze::analyze(&src, cache, opts.analysis).ok();
            analyze::load_waves(&analyze::waves_cache_path(cache, &src))
        });
        (anlz::grid(bpm, a.grid_start, duration), waves, duration, bpm)
    };
    let samples = if pdb::file_type(&sp) == 1 { std::fs::read(&dst).ok().and_then(|d| anlz::mp3_samples(&d)).unwrap_or(0) } else { 0 };
    let cues: Vec<anlz::Cue> = t.cues.iter().map(|c| c.to_anlz()).collect();
    let files = anlz::build(&sp, &base, &beats, &cues, waves.as_ref(), samples);
    let dir = anlz::dir_for(&sp);
    let abs = dst_root.join(dir.trim_start_matches('/'));
    std::fs::create_dir_all(&abs).map_err(|e| e.to_string())?;
    std::fs::write(abs.join("ANLZ0000.DAT"), &files.dat).map_err(|e| e.to_string())?;
    std::fs::write(abs.join("ANLZ0000.EXT"), &files.ext).map_err(|e| e.to_string())?;
    match &files.two_ex {
        Some(b) => std::fs::write(abs.join("ANLZ0000.2EX"), b).map_err(|e| e.to_string())?,
        None => {
            let _ = std::fs::remove_file(abs.join("ANLZ0000.2EX"));
        }
    }
    Ok(Prepared {
        item_id: t.id.clone(),
        stick_path: sp,
        size,
        analyze_path: format!("{dir}/ANLZ0000.DAT"),
        analysed_now,
        tags_written,
        copied,
        converted: target.is_some(),
        duration,
        bpm,
        note,
    })
}

/// Copies the stick's current library files into a dated backup folder and,
/// when asked, moves the OneLibrary database out of the way.
fn backup(dst_root: &Path, retire_one_library: bool) -> Result<Option<PathBuf>, String> {
    let rb = dst_root.join("PIONEER/rekordbox");
    if !rb.join("export.pdb").exists() {
        return Ok(None);
    }
    let dir = dst_root.join("PIONEER/DECKPREP").join(format!("backup-{}", chrono::Local::now().format("%Y%m%d-%H%M%S")));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    for name in ["export.pdb", "exportExt.pdb", "exportLibrary.db"] {
        let p = rb.join(name);
        if p.exists() {
            std::fs::copy(&p, dir.join(name)).map_err(|e| format!("Backup of {name} failed: {e}"))?;
        }
    }
    if retire_one_library {
        for name in ["exportLibrary.db", "exportLibrary.db-wal", "exportLibrary.db-shm"] {
            let _ = std::fs::remove_file(rb.join(name));
        }
    }
    Ok(Some(dir))
}

/// The name of the favourites playlist on the stick.
pub const FAVORITES: &str = "Favourites";
/// The playlist samples go in on the stick; read back as samples.
pub const SAMPLES: &str = "Samples";

/// Exports `tracks` from the library at `src_root`. Updates the items in
/// place (analysis results). `progress` is called as work goes.
pub fn export(
    src_root: &Path,
    tracks: &mut [TrackItem],
    playlists: &[Playlist],
    opts: &Options,
    cache: &Path,
    progress: &(dyn Fn(Progress) + Sync),
) -> Result<Report, String> {
    let dst_root = opts.destination.clone().unwrap_or_else(|| src_root.to_path_buf());
    let in_place = dst_root == src_root;
    if !dst_root.is_dir() {
        return Err(format!("{} is not available", dst_root.display()));
    }
    let src_existing = scan::read_existing(src_root);
    let dst_existing = if in_place { src_existing.clone() } else { scan::read_existing(&dst_root) };
    let src_by_path: HashMap<String, pdb::Track> =
        src_existing.iter().flat_map(|e| e.tracks.iter().map(|t| (t.file_path.clone(), t.clone()))).collect();

    // 1. Files and analysis, in parallel.
    let total = tracks.iter().filter(|t| !t.skip).count();
    let done = std::sync::atomic::AtomicUsize::new(0);
    let errors = Mutex::new(vec![]);
    let planned = plan_stick_paths(tracks, opts, in_place);
    let prepared: Vec<Prepared> = tracks
        .par_iter_mut()
        .filter(|t| !t.skip)
        .filter_map(|t| {
            let old = src_by_path.get(&t.stick_path);
            let r = prepare(t, src_root, &dst_root, in_place, opts, cache, old, &planned);
            let n = done.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
            progress(Progress { stage: "tracks".into(), done: n, total, current: t.file_name.clone() });
            match r {
                Ok(p) => Some(p),
                Err(e) => {
                    t.error = Some(e.clone());
                    errors.lock().unwrap().push((t.id.clone(), e));
                    None
                }
            }
        })
        .collect();
    let prepared: HashMap<String, Prepared> = prepared.into_iter().map(|p| (p.item_id.clone(), p)).collect();
    progress(Progress { stage: "library".into(), done: 0, total: 1, current: String::new() });

    // 2. The library. Track ids carry over from the destination's library
    //    (players' histories refer to them); new tracks get fresh ones.
    let dst_by_path: HashMap<String, pdb::Track> =
        dst_existing.iter().flat_map(|e| e.tracks.iter().map(|t| (t.file_path.clone(), t.clone()))).collect();
    let mut next_id = dst_existing.iter().flat_map(|e| e.tracks.iter().map(|t| t.id)).max().unwrap_or(0) + 1;
    let old_art: HashMap<u32, String> = dst_existing.iter().flat_map(|e| e.artwork.iter().cloned()).collect();
    let mut next_art = old_art.keys().max().copied().unwrap_or(0) + 1;
    let date = today();

    let mut artists = Names::default();
    let mut genres = Names::default();
    let mut labels = Names::default();
    let mut keys = Names::default();
    let mut albums: Vec<pdb::Album> = vec![];
    let mut album_ids: HashMap<(String, u32), u32> = HashMap::new();
    let mut artwork_rows: Vec<(u32, String)> = vec![];
    let mut rows: Vec<pdb::Track> = vec![];
    let mut id_of: HashMap<String, u32> = HashMap::new();

    for t in tracks.iter().filter(|t| !t.skip) {
        let Some(p) = prepared.get(&t.id) else { continue };
        let old = dst_by_path.get(&p.stick_path);
        let id = match old {
            Some(o) => o.id,
            None => {
                next_id += 1;
                next_id - 1
            }
        };
        id_of.insert(t.id.clone(), id);
        let tags = &t.proposed;
        let artist_id = artists.id(&tags.artist);
        let album_artist_id = if tags.album_artist.is_empty() { artist_id } else { artists.id(&tags.album_artist) };
        let album_id = if tags.album.trim().is_empty() {
            0
        } else {
            *album_ids.entry((tags.album.trim().to_string(), album_artist_id)).or_insert_with(|| {
                let id = albums.len() as u32 + 1;
                albums.push(pdb::Album { id, name: tags.album.trim().to_string(), artist_id: album_artist_id });
                id
            })
        };
        let key_name = if tags.key.is_empty() { String::new() } else { crate::keys::display(&tags.key, opts.key_notation) };

        // Artwork: a new cover gets new files; otherwise keep the stick's.
        let mut artwork_id = 0;
        let art_source = t.proposed_art.as_ref().or(if old.map(|o| o.artwork_id).unwrap_or(0) == 0 { t.current_art.as_ref() } else { None });
        if let Some(art) = art_source {
            let aid = next_art;
            next_art += 1;
            let folder = format!("/PIONEER/Artwork/{:05}", aid / 1000 + 1);
            let small = format!("{folder}/a{aid}.jpg");
            match artwork::for_stick(Path::new(&art.path)) {
                Ok((s, m)) => {
                    let dir = dst_root.join(folder.trim_start_matches('/'));
                    if std::fs::create_dir_all(&dir).is_ok()
                        && std::fs::write(dir.join(format!("a{aid}.jpg")), s).is_ok()
                        && std::fs::write(dir.join(format!("a{aid}_m.jpg")), m).is_ok()
                    {
                        artwork_rows.push((aid, small));
                        artwork_id = aid;
                    }
                }
                Err(e) => errors.lock().unwrap().push((t.id.clone(), format!("Cover: {e}"))),
            }
        } else if let Some(o) = old.filter(|o| o.artwork_id != 0) {
            if let Some(path) = old_art.get(&o.artwork_id) {
                artwork_rows.push((o.artwork_id, path.clone()));
                artwork_id = o.artwork_id;
            }
        }

        let file_name = Path::new(&p.stick_path).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        rows.push(pdb::Track {
            id,
            title: if tags.title.is_empty() { file_name.clone() } else { tags.title.clone() },
            artist_id,
            album_id,
            genre_id: genres.id(&tags.genre),
            label_id: labels.id(&tags.label),
            key_id: keys.id(&key_name),
            artwork_id,
            color_id: old.map(|o| o.color_id).unwrap_or(0),
            // Five stars is a favourite; taking the favourite away takes the five stars too.
            rating: if t.favorite { 5 } else { old.map(|o| o.rating).filter(|r| *r < 5).unwrap_or(0) },
            bpm_x100: (p.bpm * 100.0).round().max(0.0) as u32,
            duration_sec: p.duration.round().clamp(0.0, 65535.0) as u16,
            bitrate: if t.info.bitrate > 0 { t.info.bitrate } else if p.duration > 0.0 { (p.size as f64 * 8.0 / p.duration / 1000.0).round() as u32 } else { 0 },
            sample_rate: if t.info.sample_rate > 0 { t.info.sample_rate } else { 44100 },
            sample_depth: if t.info.bit_depth > 0 { t.info.bit_depth } else { 16 },
            file_size: p.size.min(u32::MAX as u64) as u32,
            file_type: pdb::file_type(&p.stick_path),
            year: tags.year.unwrap_or(0),
            play_count: old.map(|o| o.play_count).unwrap_or(0),
            comment: tags.comment.clone(),
            date_added: old.map(|o| o.date_added.clone()).filter(|d| !d.is_empty()).unwrap_or_else(|| date.clone()),
            release_date: old.map(|o| o.release_date.clone()).unwrap_or_default(),
            file_path: p.stick_path.clone(),
            file_name,
            analyze_path: p.analyze_path.clone(),
            analyze_date: if p.analysed_now || old.is_none() { date.clone() } else { old.map(|o| o.analyze_date.clone()).unwrap_or_default() },
            track_number: tags.track_number.unwrap_or(0),
            disc_number: tags.disc_number.unwrap_or(0) as u16,
            mix_name: String::new(),
        });
    }

    // Tracks left out of this run stay in the library as they were.
    if let Some(e) = dst_existing.as_ref().filter(|_| in_place) {
        let name = |v: &[(u32, String)], id: u32| v.iter().find(|(i, _)| *i == id).map(|(_, n)| n.clone()).unwrap_or_default();
        for t in tracks.iter().filter(|t| t.skip) {
            let Some(o) = dst_by_path.get(&t.stick_path) else { continue };
            let mut r = o.clone();
            r.artist_id = artists.id(&name(&e.artists, o.artist_id));
            r.genre_id = genres.id(&name(&e.genres, o.genre_id));
            r.label_id = labels.id(&name(&e.labels, o.label_id));
            r.key_id = keys.id(&name(&e.keys, o.key_id));
            r.album_id = match e.albums.iter().find(|a| a.id == o.album_id) {
                Some(a) => {
                    let aa = artists.id(&name(&e.artists, a.artist_id));
                    *album_ids.entry((a.name.clone(), aa)).or_insert_with(|| {
                        let id = albums.len() as u32 + 1;
                        albums.push(pdb::Album { id, name: a.name.clone(), artist_id: aa });
                        id
                    })
                }
                None => 0,
            };
            if let Some(path) = old_art.get(&o.artwork_id) {
                artwork_rows.push((o.artwork_id, path.clone()));
            } else {
                r.artwork_id = 0;
            }
            id_of.insert(t.id.clone(), r.id);
            rows.push(r);
        }
    }

    // 3. Playlists: the stick's own, then folders and imports (replacing
    //    playlists of the same name).
    let valid: std::collections::HashSet<u32> = rows.iter().map(|r| r.id).collect();
    let mut nodes: Vec<pdb::Node> = dst_existing.as_ref().map(|e| e.nodes.clone()).unwrap_or_default();
    let mut entries: BTreeMap<u32, Vec<u32>> = dst_existing
        .as_ref()
        .map(|e| e.entries.iter().map(|(p, ts)| (*p, ts.iter().copied().filter(|t| valid.contains(t)).collect())).collect())
        .unwrap_or_default();
    let mut wanted: Vec<(String, Vec<u32>)> = vec![];
    if opts.folder_playlists {
        let mut by_folder: BTreeMap<String, Vec<u32>> = BTreeMap::new();
        for t in tracks.iter().filter(|t| !t.folder.is_empty() && !t.sample) {
            if let Some(id) = id_of.get(&t.id) {
                by_folder.entry(t.folder.clone()).or_default().push(*id);
            }
        }
        wanted.extend(by_folder);
    }
    for pl in playlists.iter().filter(|p| p.source != "folder" && p.source != "stick") {
        wanted.push((pl.name.clone(), pl.track_ids.iter().filter_map(|i| id_of.get(i).copied()).collect()));
    }
    // Favourites, as a playlist both Pioneer and Engine DJ players list. Kept even when
    // emptied, so taking the last favourite away empties it on the stick too.
    let favorites: Vec<u32> = tracks.iter().filter(|t| t.favorite && !t.skip).filter_map(|t| id_of.get(&t.id).copied()).collect();
    let had_favorites = nodes.iter().any(|n| !n.is_folder && n.parent_id == 0 && n.name == FAVORITES);
    if !favorites.is_empty() || had_favorites {
        wanted.push((FAVORITES.into(), favorites));
    }
    // Samples, apart from the tracks. Kept when emptied, like Favourites.
    let samples: Vec<u32> = tracks.iter().filter(|t| t.sample && !t.skip).filter_map(|t| id_of.get(&t.id).copied()).collect();
    let had_samples = nodes.iter().any(|n| !n.is_folder && n.parent_id == 0 && n.name == SAMPLES);
    if !samples.is_empty() || had_samples {
        wanted.retain(|(n, _)| n != SAMPLES);
        wanted.push((SAMPLES.into(), samples));
    }
    for (name, ids) in wanted {
        if ids.is_empty() && name != FAVORITES && name != SAMPLES {
            continue;
        }
        let existing = nodes.iter().find(|n| !n.is_folder && n.parent_id == 0 && n.name.eq_ignore_ascii_case(&name)).map(|n| n.id);
        let node_id = existing.unwrap_or_else(|| {
            let id = nodes.iter().map(|n| n.id).max().unwrap_or(0) + 1;
            let order = nodes.iter().filter(|n| n.parent_id == 0).count() as u32;
            nodes.push(pdb::Node { id, parent_id: 0, sort_order: order, is_folder: false, name: name.clone() });
            id
        });
        // Keep the order the stick had, add new tracks at the end.
        let mut list: Vec<u32> = entries.get(&node_id).cloned().unwrap_or_default().into_iter().filter(|i| ids.contains(i)).collect();
        for i in ids {
            if !list.contains(&i) {
                list.push(i);
            }
        }
        entries.insert(node_id, list);
    }

    let export = pdb::Export {
        tracks: rows,
        artists: artists.rows,
        albums,
        genres: genres.rows,
        labels: labels.rows,
        keys: keys.rows,
        artwork: artwork_rows,
        nodes,
        entries: entries.into_iter().collect(),
    };
    let bytes = pdb::write(&export)?;
    let backup_dir = backup(&dst_root, opts.retire_one_library)?;
    let rb = dst_root.join("PIONEER/rekordbox");
    std::fs::create_dir_all(&rb).map_err(|e| e.to_string())?;
    let tmp = rb.join("export.pdb.deckprep-tmp");
    std::fs::write(&tmp, &bytes).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, rb.join("export.pdb")).map_err(|e| e.to_string())?;
    let mut errors = errors.into_inner().unwrap();
    let mut engine_tracks = None;
    if opts.engine_library {
        progress(Progress { stage: "engine".into(), done: 0, total: 1, current: String::new() });
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
        match engine_export::write(&dst_root, &export, now) {
            Ok(r) => engine_tracks = Some(r.tracks),
            Err(e) => errors.push(("Engine DJ library".into(), e)),
        }
    }
    progress(Progress { stage: "done".into(), done: 1, total: 1, current: String::new() });

    Ok(Report {
        tracks: export.tracks.len(),
        analysed: prepared.values().filter(|p| p.analysed_now).count(),
        tags_written: prepared.values().filter(|p| p.tags_written).count(),
        copied: prepared.values().filter(|p| p.copied).count(),
        converted: prepared.values().filter(|p| p.converted).count(),
        playlists: export.nodes.iter().filter(|n| !n.is_folder).count(),
        engine_tracks,
        errors,
        notes: {
            let mut n: Vec<(String, String)> = prepared.values().filter_map(|p| p.note.clone().map(|m| (p.item_id.clone(), m))).collect();
            n.sort();
            n
        },
        backup: backup_dir.map(|d| d.to_string_lossy().to_string()),
        destination: dst_root.to_string_lossy().to_string(),
    })
}

#[cfg(test)]
mod pattern_tests {
    use super::*;
    use crate::model::Tags;

    #[test]
    fn case_only_rename() {
        let dir = crate::testutil::dir("case-rename");
        let a = dir.join("Stereo Saved Us - Blame The Mono.mp3");
        let b = dir.join("Stereo Saved Us - Blame the Mono.mp3");
        std::fs::write(&a, b"one").unwrap();
        assert!(!taken_by_other(&a, &b), "the same file under another case isn't a clash");
        rename(&a, &b).unwrap();
        let names: Vec<String> = std::fs::read_dir(&dir).unwrap().flatten().map(|e| e.file_name().to_string_lossy().to_string()).collect();
        assert_eq!(names, vec!["Stereo Saved Us - Blame the Mono.mp3".to_string()]);
        assert_eq!(std::fs::read(&b).unwrap(), b"one");
        // A real second file is still a clash.
        let c = dir.join("Other.mp3");
        std::fs::write(&c, b"two").unwrap();
        assert!(taken_by_other(&c, &b));
    }

    #[test]
    fn fills_and_drops_empty_fields() {
        let t = Tags { artist: "Genex".into(), title: "Figura".into(), key: "6A".into(), bpm: Some(144.2), ..Default::default() };
        assert_eq!(render_pattern("{artist} - {title}", &t), "Genex - Figura");
        assert_eq!(render_pattern("{bpm} {key} {artist} - {title} [{label}]", &t), "144 6A Genex - Figura");
        assert_eq!(render_pattern("{track} - {artist} - {title}", &t), "Genex - Figura");
        assert_eq!(render_pattern("{genre}/{artist}", &t), "/Genex");
        // Other taggers' placeholders, and a field left open, are filled too.
        assert_eq!(render_pattern("{title} - %{artist", &t), "Figura - Genex");
        assert_eq!(render_pattern("%artist% - %title%", &t), "Genex - Figura");
        assert_eq!(render_pattern("${artist} - ${title}", &t), "Genex - Figura");
        assert_eq!(render_pattern("{artist} - {title} {", &t), "Genex - Figura");
        assert_eq!(render_pattern("{artist} - {nope}", &t), "Genex");
        assert_eq!(render_pattern("{artist} - {title} 100%", &t), "Genex - Figura 100%");
        assert!(check_pattern("{artist} - %{title").is_ok());
        assert_eq!(check_pattern("{artist} - {titel}"), Err("Unknown fields: titel".into()));
    }
}

#[cfg(test)]
mod favorite_tests {
    use super::*;

    /// A short WAV with a kick every half second, so analysis has something to find.
    fn write_wav(path: &Path) {
        let spec = hound::WavSpec { channels: 2, sample_rate: 44_100, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
        let mut w = hound::WavWriter::create(path, spec).unwrap();
        for i in 0..44_100 * 20 {
            let t = (i % 22_050) as f32 / 44_100.0;
            let kick = (t * 60.0 * std::f32::consts::TAU).sin() * (-t * 30.0).exp();
            let s = (kick * 20_000.0) as i16;
            w.write_sample(s).unwrap();
            w.write_sample(s).unwrap();
        }
        w.finalize().unwrap();
    }

    #[test]
    fn favourites_reach_the_stick_and_come_back() {
        let stick = std::env::temp_dir().join(format!("deckprep-fav-{}", std::process::id()));
        let cache = stick.join("cache");
        let _ = std::fs::remove_dir_all(&stick);
        std::fs::create_dir_all(stick.join("House")).unwrap();
        write_wav(&stick.join("House/Artist - One.wav"));
        write_wav(&stick.join("House/Artist - Two.wav"));

        let mut scan = scan::scan(&stick, &cache, &|_, _| {}).unwrap();
        assert!(scan.tracks.iter().all(|t| !t.favorite));
        let one = scan.tracks.iter_mut().find(|t| t.file_name.contains("One")).unwrap();
        one.favorite = true;
        assert!(one.has_changes());
        export(&stick, &mut scan.tracks, &[], &Options::default(), &cache, &|_| {}).unwrap();

        let pdb = scan::read_existing(&stick).unwrap();
        let rated: Vec<(&str, u8)> = pdb.tracks.iter().map(|t| (t.file_path.as_str(), t.rating)).collect();
        assert!(rated.iter().any(|(p, r)| p.contains("One") && *r == 5), "{rated:?}");
        assert!(rated.iter().any(|(p, r)| p.contains("Two") && *r == 0), "{rated:?}");
        let fav = pdb.nodes.iter().find(|n| n.name == FAVORITES).expect("a Favourites playlist");
        let list = &pdb.entries.iter().find(|(id, _)| *id == fav.id).unwrap().1;
        assert_eq!(list.len(), 1);

        // Read back, then taken away again: the playlist empties, the stars go.
        let mut again = scan::scan(&stick, &cache, &|_, _| {}).unwrap();
        let one = again.tracks.iter_mut().find(|t| t.file_name.contains("One")).unwrap();
        assert!(one.favorite && one.current_favorite);
        one.favorite = false;
        export(&stick, &mut again.tracks, &[], &Options::default(), &cache, &|_| {}).unwrap();
        let pdb = scan::read_existing(&stick).unwrap();
        assert!(pdb.tracks.iter().all(|t| t.rating == 0));
        let fav = pdb.nodes.iter().find(|n| n.name == FAVORITES).unwrap();
        assert!(pdb.entries.iter().find(|(id, _)| *id == fav.id).map_or(true, |(_, l)| l.is_empty()));
        let _ = std::fs::remove_dir_all(&stick);
    }

    /// Two files whose tags give the same name: both stay, the second as "(2)".
    #[test]
    fn same_names_dont_overwrite() {
        let stick = crate::testutil::dir("same-names");
        let cache = stick.join("cache");
        std::fs::create_dir_all(stick.join("Groovy")).unwrap();
        write_wav(&stick.join("Groovy/one.wav"));
        write_wav(&stick.join("Groovy/two.wav"));
        let mut scan = scan::scan(&stick, &cache, &|_, _| {}).unwrap();
        for t in scan.tracks.iter_mut() {
            t.proposed.artist = "Fender Bender".into();
            t.proposed.title = "Same".into();
        }
        let opts = Options { rename: true, file_pattern: DEFAULT_FILE_PATTERN.into(), ..Default::default() };
        let r = export(&stick, &mut scan.tracks, &[], &opts, &cache, &|_| {}).unwrap();
        assert!(r.errors.is_empty(), "{:?}", r.errors);
        let mut names: Vec<String> = std::fs::read_dir(stick.join("Groovy")).unwrap().flatten().map(|e| e.file_name().to_string_lossy().to_string()).collect();
        names.sort();
        assert_eq!(names, vec!["Fender Bender - Same (2).wav".to_string(), "Fender Bender - Same.wav".to_string()]);
        let _ = std::fs::remove_dir_all(&stick);
    }

    #[test]
    fn samples_are_kept_apart() {
        let stick = crate::testutil::dir("samples");
        let cache = stick.join("cache");
        std::fs::create_dir_all(stick.join("House")).unwrap();
        write_wav(&stick.join("House/Artist - One.wav"));
        write_wav(&stick.join("House/Air Horn.wav"));
        let mut scan = scan::scan(&stick, &cache, &|_, _| {}).unwrap();
        let horn = scan.tracks.iter_mut().find(|t| t.file_name.contains("Horn")).unwrap();
        horn.sample = true;
        assert!(horn.has_changes());
        export(&stick, &mut scan.tracks, &[], &Options::default(), &cache, &|_| {}).unwrap();
        let pdb = scan::read_existing(&stick).unwrap();
        let list = |name: &str| {
            let node = pdb.nodes.iter().find(|n| n.name == name).unwrap_or_else(|| panic!("a {name} playlist"));
            pdb.entries.iter().find(|(id, _)| *id == node.id).map(|(_, l)| l.len()).unwrap_or(0)
        };
        assert_eq!(list(SAMPLES), 1);
        assert_eq!(list("House"), 1, "the folder playlist holds the track only");
        let again = scan::scan(&stick, &cache, &|_, _| {}).unwrap();
        let horn = again.tracks.iter().find(|t| t.file_name.contains("Horn")).unwrap();
        assert!(horn.sample && horn.current_sample, "read back from the stick");
        let _ = std::fs::remove_dir_all(&stick);
    }
}
