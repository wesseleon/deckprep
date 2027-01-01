//! Writes an Engine DJ library (`Engine Library/Database2/m.db`) next to a
//! Pioneer export, so Denon and Numark players (SC6000, Prime 4, …) read the
//! same stick.
//!
//! The library is built from what the Pioneer export just wrote: the track
//! list and playlists of `export.pdb`, and the beat grid, cues and preview
//! waveform of each track's analysis files. The format is the one libdjinterop
//! documents for schema 3.0.2 (Engine DJ 4.x). Denon doesn't document it or
//! support third-party writers, so this pins that one schema.

use cdj_export::{anlz, pdb};
use flate2::{write::ZlibEncoder, Compression};
use rusqlite::{params, Connection};
use std::io::Write;
use std::path::{Path, PathBuf};

const SCHEMA: &str = include_str!("schema_3_0_2.sql");
pub const SCHEMA_VERSION: (i64, i64, i64) = (3, 0, 2);
const QUICK_CUES: usize = 8;
const LOOPS: usize = 8;
const OVERVIEW_POINTS: usize = 1024;
/// The AlbumArt row the schema starts with, meaning "no cover".
const NO_ART: i64 = 1;
/// A file in the database folder that says Deckprep wrote the library, so it may replace it.
const MARK: &str = ".deckprep";

#[derive(Debug, Default)]
pub struct Report {
    pub tracks: usize,
    pub playlists: usize,
    /// Where an Engine library that Deckprep didn't write was moved to.
    pub backup: Option<PathBuf>,
}

pub fn database_dir(stick: &Path) -> PathBuf {
    stick.join("Engine Library").join("Database2")
}

/// Writes the Engine library for `export` (the Pioneer library just written to `stick`).
///
/// The database is built on the computer's own disk, copied to the stick
/// under a new name and then moved into place. The old code built it on the
/// stick as `m.db.deckprep-tmp`: when a run stopped halfway, that file stayed
/// behind, and if it was locked (read-only), removing it failed unseen and
/// SQLite quietly opened it read-only, so every write failed with "attempt to
/// write a readonly database".
pub fn write(stick: &Path, e: &pdb::Export, now_unix: i64) -> Result<Report, String> {
    let dir = database_dir(stick);
    std::fs::create_dir_all(&dir).map_err(|err| format!("Couldn't make {}: {err}", dir.display()))?;
    let db_path = dir.join("m.db");
    clear_leftovers(&dir);
    let tmp = dir.join(format!("m.db.deckprep-tmp-{}", uuid::Uuid::new_v4().simple()));
    let local_dir = std::env::temp_dir().join(format!("deckprep-engine-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&local_dir).map_err(|err| err.to_string())?;
    let local = local_dir.join("m.db");
    let built = build(&local, stick, e, now_unix);
    let copied = built.and_then(|report| {
        std::fs::copy(&local, &tmp).map_err(|err| format!("Couldn't copy the Engine library to the stick: {err}"))?;
        Ok(report)
    });
    let _ = std::fs::remove_dir_all(&local_dir);
    let mut report = copied.inspect_err(|_| {
        let _ = std::fs::remove_file(&tmp);
    })?;
    // Keep a library Engine DJ (or another tool) made: move it aside once.
    if db_path.exists() && !dir.join(MARK).exists() {
        let aside = dir.join(format!("m.db.before-deckprep-{now_unix}"));
        unlock(&db_path);
        std::fs::rename(&db_path, &aside).map_err(|err| err.to_string())?;
        report.backup = Some(aside);
    }
    // A journal next to the old m.db would be applied to the new one.
    for stale in ["m.db-journal", "m.db-wal", "m.db-shm"] {
        let p = dir.join(stale);
        if p.exists() {
            unlock(&p);
            let _ = std::fs::remove_file(p);
        }
    }
    unlock(&db_path);
    std::fs::rename(&tmp, &db_path).map_err(|err| format!("Couldn't put the Engine library in place: {err}"))?;
    std::fs::write(dir.join(MARK), "This Engine library was written by Deckprep.\n").map_err(|err| err.to_string())?;
    Ok(report)
}

/// Makes a file writable and removable again: clears read-only permissions
/// and, on macOS, the locked flag (which FAT's read-only attribute shows as).
fn unlock(path: &Path) {
    if let Ok(meta) = std::fs::metadata(path) {
        let mut perm = meta.permissions();
        if perm.readonly() {
            #[allow(clippy::permissions_set_readonly_false)]
            perm.set_readonly(false);
            let _ = std::fs::set_permissions(path, perm);
        }
    }
    #[cfg(target_os = "macos")]
    if path.exists() {
        let _ = std::process::Command::new("/usr/bin/chflags").arg("nouchg").arg(path).status();
    }
}

/// Removes temporary files of earlier runs that stopped halfway.
fn clear_leftovers(dir: &Path) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for entry in rd.flatten() {
        if entry.file_name().to_string_lossy().starts_with("m.db.deckprep-tmp") {
            let p = entry.path();
            if std::fs::remove_file(&p).is_err() {
                unlock(&p);
                let _ = std::fs::remove_file(&p);
            }
        }
    }
}

/// Builds the whole database at `path`.
fn build(path: &Path, stick: &Path, e: &pdb::Export, now_unix: i64) -> Result<Report, String> {
    let mut report = Report::default();
    let mut db = Connection::open(path).map_err(|err| err.to_string())?;
    create(&db)?;
    let uuid = uuid::Uuid::new_v4().to_string();
    db.execute(
        "INSERT INTO Information (uuid, schemaVersionMajor, schemaVersionMinor, schemaVersionPatch, currentPlayedIndiciator, lastRekordBoxLibraryImportReadCounter) VALUES (?1, ?2, ?3, ?4, ?5, 0)",
        params![uuid, SCHEMA_VERSION.0, SCHEMA_VERSION.1, SCHEMA_VERSION.2, now_unix],
    )
    .map_err(|err| err.to_string())?;
    let tx = db.transaction().map_err(|err| err.to_string())?;
    let ids = tracks(&tx, stick, e, now_unix)?;
    report.tracks = ids.len();
    report.playlists = playlists(&tx, e, &ids, &uuid, now_unix)?;
    tx.commit().map_err(|err| err.to_string())?;
    // One file, nothing left in a journal.
    db.execute_batch("PRAGMA journal_mode = DELETE;").map_err(|err| err.to_string())?;
    db.close().map_err(|(_, err)| err.to_string())?;
    Ok(report)
}

fn create(db: &Connection) -> Result<(), String> {
    db.execute_batch(SCHEMA).map_err(|err| format!("Couldn't create the Engine library: {err}"))
}

fn name(rows: &[(u32, String)], id: u32) -> String {
    rows.iter().find(|r| r.0 == id).map(|r| r.1.clone()).unwrap_or_default()
}

/// Inserts the tracks with their performance data; gives the Engine id per Pioneer id.
fn tracks(db: &Connection, stick: &Path, e: &pdb::Export, now: i64) -> Result<std::collections::HashMap<u32, i64>, String> {
    let mut ids = std::collections::HashMap::new();
    let mut art_ids: std::collections::HashMap<u32, i64> = std::collections::HashMap::new();
    for t in &e.tracks {
        let rel = format!("..{}", t.file_path); // relative to "Engine Library"
        let ext = Path::new(&t.file_name).extension().and_then(|x| x.to_str()).unwrap_or("").to_ascii_lowercase();
        let key = engine_key(&name(&e.keys, t.key_id));
        let album = e.albums.iter().find(|a| a.id == t.album_id).map(|a| a.name.clone()).unwrap_or_default();
        let bpm = t.bpm_x100 as f64 / 100.0;
        let art = match art_ids.get(&t.artwork_id) {
            Some(id) => Some(*id),
            None => album_art(db, stick, e, t.artwork_id)?.inspect(|id| {
                art_ids.insert(t.artwork_id, *id);
            }),
        };
        let added = date_unix(&t.date_added).unwrap_or(now);
        db.execute(
            "INSERT INTO Track (playOrder, length, bpm, year, path, filename, bitrate, bpmAnalyzed, albumArtId, fileBytes, title, artist, album, genre, comment, label, composer, remixer, key, rating, albumArt, timeLastPlayed, isPlayed, fileType, isAnalyzed, dateCreated, dateAdded, isAvailable, isMetadataOfPackedTrackChanged, isPerfomanceDataOfPackedTrackChanged, playedIndicator, isMetadataImported, pdbImportKey, streamingSource, uri, isBeatGridLocked, streamingFlags, explicitLyrics, lastEditTime)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, NULL, NULL, ?17, ?18, NULL, NULL, 0, ?19, 1, ?20, ?20, 1, 0, 0, NULL, 1, 0, NULL, NULL, 0, 0, 0, ?21)",
            params![
                (t.track_number > 0).then_some(t.track_number as i64),
                t.duration_sec as i64,
                (bpm > 0.0).then_some(bpm.round() as i64),
                (t.year > 0).then_some(t.year as i64),
                rel,
                t.file_name,
                (t.bitrate > 0).then_some(t.bitrate as i64),
                (bpm > 0.0).then_some(bpm),
                art.unwrap_or(NO_ART),
                t.file_size as i64,
                t.title,
                name(&e.artists, t.artist_id),
                album,
                name(&e.genres, t.genre_id),
                t.comment,
                name(&e.labels, t.label_id),
                key,
                t.rating as i64 * 20,
                ext,
                added,
                now,
            ],
        )
        .map_err(|err| format!("Couldn't add {} to the Engine library: {err}", t.file_name))?;
        let id = db.last_insert_rowid();
        ids.insert(t.id, id);
        let perf = performance(stick, t, key.unwrap_or(0));
        db.execute(
            "UPDATE PerformanceData SET trackData = ?1, overviewWaveFormData = ?2, beatData = ?3, quickCues = ?4, loops = ?5, thirdPartySourceId = 0, activeOnLoadLoops = NULL WHERE trackId = ?6",
            params![perf.track_data, perf.overview, perf.beat_data, perf.quick_cues, perf.loops, id],
        )
        .map_err(|err| err.to_string())?;
    }
    Ok(ids)
}

fn album_art(db: &Connection, stick: &Path, e: &pdb::Export, artwork_id: u32) -> Result<Option<i64>, String> {
    let Some((_, path)) = e.artwork.iter().find(|a| a.0 == artwork_id && artwork_id != 0) else { return Ok(None) };
    // Prefer the large cover rekordbox keeps next to the thumbnail.
    let small = stick.join(path.trim_start_matches('/'));
    let large = small.with_file_name(small.file_stem().map(|s| format!("{}_m.jpg", s.to_string_lossy())).unwrap_or_default());
    let Ok(bytes) = std::fs::read(&large).or_else(|_| std::fs::read(&small)) else { return Ok(None) };
    use sha1::Digest;
    let hash = sha1::Sha1::digest(&bytes).iter().map(|b| format!("{b:02x}")).collect::<String>();
    if let Ok(id) = db.query_row("SELECT id FROM AlbumArt WHERE hash = ?1", params![hash], |r| r.get::<_, i64>(0)) {
        return Ok(Some(id));
    }
    db.execute("INSERT INTO AlbumArt (hash, albumArt) VALUES (?1, ?2)", params![hash, bytes]).map_err(|err| err.to_string())?;
    Ok(Some(db.last_insert_rowid()))
}

/// Playlists and folders in the Pioneer order. Engine keeps siblings as a linked list
/// (`nextListId`); its triggers link a new list in after the last one when it has 0.
fn playlists(db: &Connection, e: &pdb::Export, ids: &std::collections::HashMap<u32, i64>, uuid: &str, now: i64) -> Result<usize, String> {
    let mut engine_id: std::collections::HashMap<u32, i64> = std::collections::HashMap::new();
    let mut count = 0;
    // Parents before children, siblings in their order.
    let mut pending: Vec<&pdb::Node> = e.nodes.iter().collect();
    pending.sort_by_key(|n| (n.parent_id, n.sort_order));
    let mut guard = 0;
    while !pending.is_empty() && guard < 64 {
        guard += 1;
        let mut later = vec![];
        for n in pending {
            let parent = if n.parent_id == 0 { Some(0) } else { engine_id.get(&n.parent_id).copied() };
            let Some(parent) = parent else {
                later.push(n);
                continue;
            };
            let title = unique_title(db, &n.name, parent)?;
            db.execute(
                "INSERT INTO Playlist (title, parentListId, isPersisted, nextListId, lastEditTime, isExplicitlyExported) VALUES (?1, ?2, 1, 0, ?3, 1)",
                params![title, parent, now],
            )
            .map_err(|err| format!("Couldn't add the playlist {}: {err}", n.name))?;
            let list = db.last_insert_rowid();
            engine_id.insert(n.id, list);
            if !n.is_folder {
                count += 1;
                let tracks = e.entries.iter().find(|(p, _)| *p == n.id).map(|(_, ts)| ts.as_slice()).unwrap_or(&[]);
                let mut prev: Option<i64> = None;
                let mut seen = std::collections::HashSet::new();
                for tid in tracks.iter().filter_map(|t| ids.get(t)).filter(|t| seen.insert(**t)) {
                    db.execute(
                        "INSERT INTO PlaylistEntity (listId, trackId, databaseUuid, nextEntityId, membershipReference) VALUES (?1, ?2, ?3, 0, 0)",
                        params![list, tid, uuid],
                    )
                    .map_err(|err| err.to_string())?;
                    let entity = db.last_insert_rowid();
                    if let Some(p) = prev {
                        db.execute("UPDATE PlaylistEntity SET nextEntityId = ?1 WHERE id = ?2", params![entity, p]).map_err(|err| err.to_string())?;
                    }
                    prev = Some(entity);
                }
            }
        }
        pending = later;
    }
    Ok(count)
}

fn unique_title(db: &Connection, title: &str, parent: i64) -> Result<String, String> {
    let taken = |t: &str| db.query_row("SELECT COUNT(*) FROM Playlist WHERE title = ?1 AND parentListId = ?2", params![t, parent], |r| r.get::<_, i64>(0)).map(|n| n > 0);
    let base = if title.trim().is_empty() { "Playlist" } else { title };
    let mut t = base.to_string();
    let mut n = 2;
    while taken(&t).map_err(|err| err.to_string())? {
        t = format!("{base} {n}");
        n += 1;
    }
    Ok(t)
}

struct Performance {
    track_data: Vec<u8>,
    overview: Vec<u8>,
    beat_data: Vec<u8>,
    quick_cues: Vec<u8>,
    loops: Vec<u8>,
}

fn performance(stick: &Path, t: &pdb::Track, key: i64) -> Performance {
    let dat_path = stick.join(t.analyze_path.trim_start_matches('/'));
    let dat = std::fs::read(&dat_path).ok();
    let ext = std::fs::read(dat_path.with_extension("EXT")).ok();
    let rate = if t.sample_rate > 0 { t.sample_rate as f64 } else { 44_100.0 };
    let samples = (t.duration_sec as f64 * rate).round();
    let at = |ms: u32| ms as f64 / 1000.0 * rate;

    let mut td = vec![];
    td.extend(rate.to_be_bytes());
    td.extend((samples as i64).to_be_bytes());
    td.extend((key as i32).to_be_bytes());
    for _ in 0..3 {
        td.extend(0f64.to_be_bytes()); // average loudness, unknown
    }

    let beats = dat.as_deref().map(anlz::read_beats).unwrap_or_default();
    let markers = beat_markers(&beats, &at);
    let mut bd = vec![];
    bd.extend(rate.to_be_bytes());
    bd.extend(samples.to_be_bytes());
    bd.push(u8::from(!markers.is_empty()));
    for _ in 0..2 {
        // The default and the adjusted grid: the same.
        bd.extend((markers.len() as i64).to_be_bytes());
        for m in &markers {
            bd.extend(m.0.to_le_bytes());
            bd.extend(m.1.to_le_bytes());
            bd.extend(m.2.to_le_bytes());
            bd.extend(0i32.to_le_bytes());
        }
    }

    let cues = anlz::read_cues(dat.as_deref(), ext.as_deref());
    let mut qc = vec![];
    qc.extend((QUICK_CUES as i64).to_be_bytes());
    for slot in 1..=QUICK_CUES as u32 {
        match cues.iter().find(|c| c.hot == slot) {
            Some(c) => {
                let label: Vec<u8> = c.comment.bytes().take(255).collect();
                qc.push(label.len() as u8);
                qc.extend(&label);
                qc.extend(at(c.ms).to_be_bytes());
                let (r, g, b) = PAD_COLOURS[(slot - 1) as usize];
                qc.extend([0xFF, r, g, b]);
            }
            None => {
                qc.push(0);
                qc.extend((-1f64).to_be_bytes());
                qc.extend([0, 0, 0, 0]);
            }
        }
    }
    // The main cue: the first memory cue, else the first beat.
    let main = cues.iter().filter(|c| c.hot == 0).map(|c| c.ms).min().map(at).or_else(|| markers.first().map(|m| m.0.max(0.0))).unwrap_or(0.0);
    qc.extend(main.to_be_bytes());
    qc.push(0);
    qc.extend(main.to_be_bytes());

    // Loops: hot cue loops as Engine's saved loops, in their slots.
    let mut lp = vec![];
    lp.extend((LOOPS as i64).to_le_bytes());
    for slot in 1..=LOOPS as u32 {
        match cues.iter().find(|c| c.hot == slot && c.loop_end_ms.is_some()) {
            Some(c) => {
                lp.push(0);
                lp.extend(at(c.ms).to_le_bytes());
                lp.extend(at(c.loop_end_ms.unwrap_or(c.ms)).to_le_bytes());
                lp.extend([1, 1]);
                let (r, g, b) = PAD_COLOURS[(slot - 1) as usize];
                lp.extend([0xFF, r, g, b]);
            }
            None => {
                lp.push(0);
                lp.extend((-1f64).to_le_bytes());
                lp.extend((-1f64).to_le_bytes());
                lp.extend([0, 0, 0, 0, 0, 0]);
            }
        }
    }

    Performance {
        track_data: compress(&td),
        overview: compress(&overview(dat.as_deref(), samples, rate)),
        beat_data: compress(&bd),
        quick_cues: compress(&qc),
        loops: lp, // Engine keeps loops uncompressed.
    }
}

/// Engine's pad colours for A–H (its defaults), so pads light as on the players.
use cdj_export::anlz::HOT_CUE_COLOURS as PAD_COLOURS;

/// Beat grid markers (sample offset, beat number, beats to the next marker): one at
/// the start, one at each tempo change and one at the last beat. Beat numbers keep the
/// bars: a multiple of four is a downbeat.
fn beat_markers(beats: &[anlz::Beat], at: &dyn Fn(u32) -> f64) -> Vec<(f64, i64, i32)> {
    let Some(first) = beats.first() else { return vec![] };
    let start = first.number.saturating_sub(1) as i64; // first beat's place in its bar
    let mut out: Vec<(f64, i64)> = vec![(at(first.ms), start)];
    for (i, w) in beats.windows(2).enumerate() {
        if w[1].bpm_x100 != w[0].bpm_x100 {
            out.push((at(w[1].ms), start + i as i64 + 1));
        }
    }
    let last = (at(beats[beats.len() - 1].ms), start + beats.len() as i64 - 1);
    if out.last().map(|m| m.1) != Some(last.1) {
        out.push(last);
    }
    let n = out.len();
    out.iter()
        .enumerate()
        .map(|(i, m)| (m.0, m.1, if i + 1 < n { (out[i + 1].1 - m.1) as i32 } else { 0 }))
        .collect()
}

/// Engine's overview: 1024 points of low/mid/high, from the Pioneer preview's heights.
fn overview(dat: Option<&[u8]>, samples: f64, rate: f64) -> Vec<u8> {
    let preview: Vec<u8> = dat
        .map(anlz::tags)
        .unwrap_or_default()
        .into_iter()
        .find(|(cc, _)| cc == b"PWAV")
        .and_then(|(_, t)| {
            let len_header = u32::from_be_bytes(t.get(4..8)?.try_into().ok()?) as usize;
            t.get(len_header..).map(|b| b.to_vec())
        })
        .unwrap_or_default();
    let mut out = vec![];
    if preview.is_empty() || samples <= 0.0 {
        out.extend(0i64.to_be_bytes());
        out.extend(0i64.to_be_bytes());
        out.extend(0f64.to_be_bytes());
        out.extend([0, 0, 0]);
        return out;
    }
    let q = ((rate as i64 / 210) * 2).max(1);
    let per_point = ((samples as i64 / q) * q) as f64 / OVERVIEW_POINTS as f64;
    out.extend((OVERVIEW_POINTS as i64).to_be_bytes());
    out.extend((OVERVIEW_POINTS as i64).to_be_bytes());
    out.extend(per_point.to_be_bytes());
    let mut max = [0u8; 3];
    for i in 0..OVERVIEW_POINTS {
        let b = preview[i * preview.len() / OVERVIEW_POINTS];
        let height = ((b & 0x1F) as u32 * 255 / 31) as u8;
        let white = (b >> 5) as u32; // 0–7: more white is more treble
        let p = [height, (height as u32 * 3 / 4) as u8, (height as u32 * white / 7) as u8];
        for k in 0..3 {
            max[k] = max[k].max(p[k]);
        }
        out.extend(p);
    }
    out.extend(max);
    out
}

/// Qt's qCompress layout, which Engine uses: the length, big-endian, then zlib.
fn compress(data: &[u8]) -> Vec<u8> {
    let mut out = (data.len() as u32).to_be_bytes().to_vec();
    let mut z = ZlibEncoder::new(Vec::new(), Compression::default());
    z.write_all(data).ok();
    out.extend(z.finish().unwrap_or_default());
    out
}

/// Engine's key number: 0 C, 1 Am, 2 G, 3 Em … round the circle of fifths, major then
/// minor, so Camelot nB is 2·((n−8) mod 12) and nA one more.
pub fn engine_key(name: &str) -> Option<i64> {
    let s = name.trim();
    if s.is_empty() {
        return None;
    }
    // Camelot: "8A", "12B".
    let (num, letter) = s.split_at(s.len() - 1);
    if let Ok(n) = num.parse::<i64>() {
        if (1..=12).contains(&n) {
            match letter.to_ascii_uppercase().as_str() {
                "B" => return Some(2 * ((n - 8).rem_euclid(12))),
                "A" => return Some(2 * ((n - 8).rem_euclid(12)) + 1),
                _ => {}
            }
        }
    }
    // Musical: "Am", "F#m", "Db", "Bbmin", "C major".
    let lower: Vec<char> = s.to_lowercase().chars().filter(|c| !c.is_whitespace()).collect();
    let base = match lower.first()? {
        'c' => 0,
        'd' => 2,
        'e' => 4,
        'f' => 5,
        'g' => 7,
        'a' => 9,
        'b' => 11,
        _ => return None,
    };
    // After the note, a "b" can only be a flat.
    let (shift, rest) = match lower.get(1) {
        Some('#') | Some('♯') => (1, 2),
        Some('b') | Some('♭') => (-1, 2),
        _ => (0, 1),
    };
    let tail: String = lower[rest..].iter().collect();
    let minor = tail.starts_with('m') && !tail.starts_with("maj");
    let pitch = (base + shift + 12) % 12;
    // Steps round the circle of fifths from C (major) or A minor.
    let fifths = |p: i64| (p * 7).rem_euclid(12);
    Some(if minor { 2 * fifths((pitch + 3) % 12) + 1 } else { 2 * fifths(pitch) })
}

/// "YYYY-MM-DD" as Unix seconds (midnight UTC).
fn date_unix(s: &str) -> Option<i64> {
    let mut it = s.split('-').map(|p| p.parse::<i64>().ok());
    let (y, m, d) = (it.next()??, it.next()??, it.next()??);
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    // Days from the civil date (Howard Hinnant's algorithm).
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    Some((era * 146_097 + doe - 719_468) * 86_400)
}

#[cfg(test)]
mod tests;
