//! Audio analysis: tempo, beat grid, key, loudness and waveforms, from one
//! decode of the file. Waveforms are cached so exporting doesn't decode
//! again.

use crate::model::Analysis;
use cdj_export::anlz::Waves;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Options {
    pub min_bpm: f64,
    pub max_bpm: f64,
    /// Snap a BPM within 0.03 of a whole number to it, as most electronic
    /// music is produced on a whole-number tempo. (Further off and the grid
    /// would drift audibly by the end of a long track.)
    pub round_bpm: bool,
}

impl Default for Options {
    fn default() -> Self {
        Options { min_bpm: 85.0, max_bpm: 175.0, round_bpm: true }
    }
}

/// Where the waveforms of a file are cached: named after its name (without
/// extension, so fixing one keeps the cache), size and modification time,
/// so an edited file gets analysed afresh.
pub fn waves_cache_path(cache: &Path, file: &Path) -> PathBuf {
    let meta = std::fs::metadata(file).ok();
    let size = meta.as_ref().map(|m| m.len()).unwrap_or(0);
    let mtime = meta
        .and_then(|m| m.modified().ok())
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let stem = file.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    let key = format!("{stem}|{size}|{mtime}");
    cache.join("waves").join(format!("{}.bin", sha1_smol::Sha1::from(key).digest()))
}

/// What the analysis found, cached beside the waveforms, so a reopened stick (where the
/// tracks are already Ready) still knows each track's grid, key and energy for mix points.
pub fn load_analysis(cache: &Path, file: &Path) -> Option<Analysis> {
    let b = std::fs::read(waves_cache_path(cache, file).with_extension("json")).ok()?;
    serde_json::from_slice(&b).ok()
}

/// Caches `a` for `file` as it is now. Called again after Apply rewrites a file's tags,
/// which changes its modification time and so the cache key.
pub fn save_analysis(cache: &Path, file: &Path, a: &Analysis) {
    let p = waves_cache_path(cache, file).with_extension("json");
    if let (Some(dir), Ok(json)) = (p.parent(), serde_json::to_vec(a)) {
        let _ = std::fs::create_dir_all(dir);
        let _ = std::fs::write(p, json);
    }
}

fn save_waves(path: &Path, w: &Waves) -> std::io::Result<()> {
    std::fs::create_dir_all(path.parent().unwrap())?;
    let mut out = vec![];
    for part in [&w.preview, &w.tiny, &w.detail, &w.bands] {
        out.extend((part.len() as u32).to_le_bytes());
        out.extend(part.iter());
    }
    std::fs::write(path, out)
}

pub fn load_waves(path: &Path) -> Option<Waves> {
    let b = std::fs::read(path).ok()?;
    let mut parts = vec![];
    let mut p = 0usize;
    for _ in 0..3 {
        let n = u32::from_le_bytes(b.get(p..p + 4)?.try_into().ok()?) as usize;
        parts.push(b.get(p + 4..p + 4 + n)?.to_vec());
        p += 4 + n;
    }
    // Caches from before the 3-band waveform end here.
    let bands = b.get(p..p + 4).and_then(|l| {
        let n = u32::from_le_bytes(l.try_into().ok()?) as usize;
        b.get(p + 4..p + 4 + n).map(<[u8]>::to_vec)
    });
    let detail = parts.pop()?;
    let tiny = parts.pop()?;
    let preview = parts.pop()?;
    Some(Waves { preview, tiny, detail, bands: bands.unwrap_or_default() })
}

const FULL_RATE: f64 = 44_100.0;

/// Halves the sample rate in place: each pair averaged (a gentle low-pass, enough for analysis).
fn halve(mut x: Vec<f32>) -> Vec<f32> {
    let n = x.len() / 2;
    for i in 0..n {
        x[i] = (x[2 * i] + x[2 * i + 1]) * 0.5;
    }
    x.truncate(n);
    x.shrink_to_fit();
    x
}

/// Snaps 123.98 to 124, leaves 123.9 alone.
fn round_bpm(bpm: f64) -> f64 {
    let r = bpm.round();
    if (bpm - r).abs() <= 0.03 { r } else { (bpm * 100.0).round() / 100.0 }
}

/// Decodes and analyses one file, and caches its waveforms in `cache`.
pub fn analyze(path: &Path, cache: &Path, opts: Options) -> Result<Analysis, String> {
    // Decode at the full rate for the quality checks (they need the highs up to 22 kHz),
    // then halve it for tempo and key, which work at 22 050 Hz.
    let full = match beatgrid::decode::decode_file(path, FULL_RATE) {
        Ok(t) => t,
        // HE-AAC and files whose name says another format: Deckprep's own decoder.
        Err(_) => {
            let pcm = crate::decode::decode(path).map_err(|e| format!("Couldn't decode: {e}"))?;
            let pcm = crate::convert::resample(pcm, FULL_RATE as u32).map_err(|e| format!("Couldn't decode: {e}"))?;
            let (mut l, mut r) = (Vec::with_capacity(pcm.frames()), Vec::with_capacity(pcm.frames()));
            for f in pcm.samples.chunks_exact(pcm.channels) {
                l.push(f[0]);
                r.push(if pcm.channels > 1 { f[1] } else { f[0] });
            }
            beatgrid::track::Track::new(l, r, FULL_RATE)
        }
    };
    let lossless = crate::tags::read(path).map(|r| r.info.lossless).unwrap_or(false);
    let mut q = crate::quality::check(&full.left, &full.right, full.sample_rate, lossless);
    if crate::decode::is_he_aac(path) {
        q.issues.push(crate::quality::Issue {
            kind: "heAac".into(),
            text: "HE-AAC: players decode only its AAC-LC core, so it sounds dull on them. Convert it (Settings, Output) to play it in full.".into(),
        });
    }
    let beatgrid::track::Track { left, right, .. } = full;
    let track = beatgrid::track::Track::new(halve(left), halve(right), beatgrid::analysis::RATE);
    let range = beatgrid::TempoRange { min: opts.min_bpm, max: opts.max_bpm };
    let a = beatgrid::analysis::analyze(&track, range);
    let rate = track.sample_rate;
    let mono: Vec<f32> = track.left.iter().zip(track.right.iter()).map(|(l, r)| (l + r) * 0.5).collect();
    let duration = mono.len() as f64 / rate;
    if let Some(w) = cdj_export::wave::compute_from_samples(&mono, rate as u32) {
        save_waves(&waves_cache_path(cache, path), &w).map_err(|e| e.to_string())?;
    }
    let bpm = if a.bpm > 0.0 && opts.round_bpm { round_bpm(a.bpm) } else { (a.bpm * 100.0).round() / 100.0 };
    // A rounded tempo moves later beats; keep the first downbeat where it was.
    let found = Analysis {
        bpm,
        grid_start: a.grid_start,
        key: a.key,
        beat_confidence: a.beat_confidence,
        key_confidence: a.key_confidence,
        lufs: a.lufs,
        energy: a.energy,
        duration,
        peak_db: Some(q.peak_db),
        cutoff_hz: q.cutoff_hz,
        issues: q.issues,
    };
    save_analysis(cache, path, &found);
    Ok(found)
}

#[cfg(test)]
mod tests {
    #[test]
    fn analysis_is_cached_per_file() {
        let dir = std::env::temp_dir().join(format!("deckprep-analysis-{}", std::process::id()));
        let (cache, file) = (dir.join("cache"), dir.join("a.flac"));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(&file, b"audio").unwrap();
        let a = crate::model::Analysis { bpm: 124.0, key: "8A".into(), energy: 7, ..Default::default() };
        assert!(super::load_analysis(&cache, &file).is_none());
        super::save_analysis(&cache, &file, &a);
        assert_eq!(super::load_analysis(&cache, &file), Some(a));
        // A changed file is a new key: its old analysis is not used.
        std::fs::write(&file, b"other audio").unwrap();
        assert!(super::load_analysis(&cache, &file).is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn rounding() {
        assert_eq!(super::round_bpm(123.98), 124.0);
        assert_eq!(super::round_bpm(123.9), 123.9);
        assert_eq!(super::round_bpm(127.0249), 127.0);
        assert_eq!(super::round_bpm(127.04), 127.04);
    }
}
