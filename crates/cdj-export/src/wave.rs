//! Waveforms for tracks Rekordbox never analyzed: the 400-column preview
//! (PWAV), the 100-column tiny one (PWV2) and the 150-per-second scrolling
//! detail (PWV3). macOS's `afconvert` decodes the audio (any format Core
//! Audio reads) to 11 kHz mono WAV in a temp file. Height is the peak
//! level; the "whiteness" bits carry brightness (how much of the signal is
//! high frequency), as Rekordbox's blue waveforms do.

use crate::anlz::Waves;
use std::path::Path;

const DETAIL_PER_SEC: f64 = 150.0;
const RATE: u32 = 11025;

/// Per 1/150 s: peak (0–1), sum |x|, sum |Δx|.
struct Column {
    peak: f32,
    abs: f64,
    diff: f64,
}

/// 16-bit mono PCM samples of a WAV file and its rate.
fn wav_samples(b: &[u8]) -> Option<(Vec<i16>, u32)> {
    if b.len() < 12 || &b[..4] != b"RIFF" || &b[8..12] != b"WAVE" {
        return None;
    }
    let (mut rate, mut channels, mut bits) = (0u32, 0u16, 0u16);
    let mut p = 12;
    while p + 8 <= b.len() {
        let id = &b[p..p + 4];
        let len = u32::from_le_bytes(b[p + 4..p + 8].try_into().ok()?) as usize;
        let body = &b[p + 8..(p + 8 + len).min(b.len())];
        if id == b"fmt " && body.len() >= 16 {
            channels = u16::from_le_bytes([body[2], body[3]]);
            rate = u32::from_le_bytes(body[4..8].try_into().ok()?);
            bits = u16::from_le_bytes([body[14], body[15]]);
        } else if id == b"data" {
            if channels != 1 || bits != 16 || rate == 0 {
                return None;
            }
            return Some((body.chunks_exact(2).map(|c| i16::from_le_bytes([c[0], c[1]])).collect(), rate));
        }
        p += 8 + len + (len & 1);
    }
    None
}

fn columns(samples: &[i16], rate: u32) -> Vec<Column> {
    columns_f32(samples.iter().map(|s| *s as f32 / 32768.0), samples.len(), rate)
}

fn columns_f32(samples: impl Iterator<Item = f32>, len: usize, rate: u32) -> Vec<Column> {
    let per_col = rate as f64 / DETAIL_PER_SEC;
    let n = (len as f64 / per_col).ceil() as usize;
    if n == 0 {
        return vec![];
    }
    let mut cols: Vec<Column> = (0..n).map(|_| Column { peak: 0.0, abs: 0.0, diff: 0.0 }).collect();
    let mut prev = 0f32;
    for (i, x) in samples.enumerate() {
        let c = &mut cols[((i as f64 / per_col) as usize).min(n - 1)];
        c.peak = c.peak.max(x.abs());
        c.abs += x.abs() as f64;
        c.diff += (x - prev).abs() as f64;
        prev = x;
    }
    cols
}

/// A temp-file name unique within this machine: process id plus a counter.
fn unique() -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static N: AtomicU64 = AtomicU64::new(0);
    format!("{}-{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed))
}

fn decode_columns(path: &Path) -> Option<Vec<Column>> {
    let tmp = std::env::temp_dir().join(format!("cdj-export-wave-{}.wav", unique()));
    let ok = std::process::Command::new("/usr/bin/afconvert")
        .args(["-f", "WAVE", "-d", &format!("LEI16@{}", RATE), "-c", "1"])
        .arg(path)
        .arg(&tmp)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    let bytes = std::fs::read(&tmp).ok();
    let _ = std::fs::remove_file(&tmp);
    let (samples, rate) = wav_samples(&bytes.filter(|_| ok)?)?;
    let cols = columns(&samples, rate);
    (cols.len() > 10).then_some(cols)
}

/// Brightness 0–7 from how jagged the signal is (|Δx| relative to |x|).
fn whiteness(abs: f64, diff: f64) -> u8 {
    if abs <= 1e-9 {
        return 0;
    }
    ((diff / abs) * 7.0).round().clamp(0.0, 7.0) as u8
}

fn encode(peak: f32, scale: f32, max: u8, white: u8) -> u8 {
    let h = (peak.min(1.0) * scale).round().clamp(0.0, max as f32) as u8;
    h | (white << 5)
}

/// Groups detail columns into `n` columns.
fn resample(cols: &[Column], n: usize, scale: f32, max: u8, with_white: bool) -> Vec<u8> {
    (0..n)
        .map(|i| {
            let a = i * cols.len() / n;
            let b = ((i + 1) * cols.len() / n).max(a + 1).min(cols.len());
            let s = &cols[a..b];
            let peak = s.iter().map(|c| c.peak).fold(0.0, f32::max);
            let white = if with_white { whiteness(s.iter().map(|c| c.abs).sum(), s.iter().map(|c| c.diff).sum()) } else { 0 };
            encode(peak, scale, max, white)
        })
        .collect()
}

pub fn compute(path: &Path) -> Option<Waves> {
    waves_from_columns(decode_columns(path)?)
}

/// Waveforms from mono samples you already decoded (any platform). Samples
/// are -1..1; `rate` is their sample rate. Brightness is measured at
/// 11 025 Hz, as [`compute`] does, so other rates are averaged down first.
/// (Added by Deckprep.)
pub fn compute_from_samples(samples: &[f32], rate: u32) -> Option<Waves> {
    let step = (rate / RATE).max(1) as usize;
    let down: Vec<f32> = samples.chunks(step).map(|c| c.iter().sum::<f32>() / c.len() as f32).collect();
    let cols = columns_f32(down.iter().copied(), down.len(), rate / step as u32);
    if cols.len() <= 10 {
        return None;
    }
    let mut w = waves_from_columns(cols)?;
    w.bands = bands(samples, rate, w.detail.len());
    Some(w)
}

/// The 3-band detail (PWV7) from a stick's `.2EX` file, as mid, high, low per column.
pub fn bands_from_2ex(two_ex: &[u8]) -> Option<Vec<u8>> {
    let (_, t) = crate::anlz::tags(two_ex).into_iter().find(|(c, _)| c == b"PWV7")?;
    let h = u32::from_be_bytes(t.get(4..8)?.try_into().ok()?) as usize;
    let per = u32::from_be_bytes(t.get(12..16)?.try_into().ok()?) as usize;
    let data = t.get(h..)?;
    // Three bytes per entry is what the players write; anything else, take the first three.
    Some(if per == 3 { data.to_vec() } else { data.chunks_exact(per.max(3)).flat_map(|c| c[..3].to_vec()).collect() })
}

/// `n` columns of low, mid, high (0–255, the loudest band at 255) from 3-band detail in
/// the players' order, for drawing.
pub fn overview(bands: &[u8], n: usize) -> Vec<u8> {
    let cols = bands.len() / 3;
    if cols == 0 || n == 0 {
        return vec![];
    }
    let mut out = Vec::with_capacity(n * 3);
    for i in 0..n {
        let a = i * cols / n;
        let b = ((i + 1) * cols / n).max(a + 1).min(cols);
        let max = |band: usize| (a..b).map(|c| bands[c * 3 + band]).max().unwrap_or(0);
        out.extend([max(2), max(0), max(1)]);
    }
    let top = *out.iter().max().unwrap_or(&0) as f32;
    if top > 0.0 {
        out.iter_mut().for_each(|v| *v = (*v as f32 * 255.0 / top).round() as u8);
    }
    out
}

/// Where the bass ends and the highs start, in Hz: about where the players' own EQs split.
const LOW_SPLIT: f32 = 200.0;
const HIGH_SPLIT: f32 = 2_500.0;
/// The tallest band value written. The players' own scale isn't documented; this keeps
/// a loud track well inside one byte.
const BAND_MAX: f32 = 120.0;

/// Peak level of the bass, mids and highs per 1/150 s, in the CDJ-3000's order:
/// mid, high, low. Two one-pole low-passes split the signal into three bands.
pub fn bands(samples: &[f32], rate: u32, columns: usize) -> Vec<u8> {
    if columns == 0 || rate == 0 || samples.is_empty() {
        return vec![];
    }
    let coef = |hz: f32| 1.0 - (-2.0 * std::f32::consts::PI * hz / rate as f32).exp();
    let (a_low, a_high) = (coef(LOW_SPLIT), coef(HIGH_SPLIT));
    let (mut lp_low, mut lp_high) = (0f32, 0f32);
    let per_col = samples.len() as f64 / columns as f64;
    let mut peaks = vec![[0f32; 3]; columns];
    for (i, x) in samples.iter().enumerate() {
        lp_low += a_low * (x - lp_low);
        lp_high += a_high * (x - lp_high);
        let (low, mid, high) = (lp_low, lp_high - lp_low, x - lp_high);
        let p = &mut peaks[((i as f64 / per_col) as usize).min(columns - 1)];
        p[0] = p[0].max(mid.abs());
        p[1] = p[1].max(high.abs());
        p[2] = p[2].max(low.abs());
    }
    // One scale for all three, so a track heavy on bass shows it.
    let top = peaks.iter().flat_map(|p| p.iter()).fold(0f32, |m, v| m.max(*v)).max(1e-6);
    peaks.iter().flat_map(|p| p.map(|v| ((v / top) * BAND_MAX).round() as u8)).collect()
}

fn waves_from_columns(cols: Vec<Column>) -> Option<Waves> {
    // Scale so the loudest part fills the display, as Rekordbox does.
    let top = cols.iter().map(|c| c.peak).fold(0.0, f32::max).max(1e-6);
    let norm: Vec<Column> = cols.into_iter().map(|c| Column { peak: c.peak / top, ..c }).collect();
    Some(Waves {
        preview: resample(&norm, 400, 24.0, 31, true),
        tiny: resample(&norm, 100, 15.0, 15, false),
        detail: norm.iter().map(|c| encode(c.peak, 31.0, 31, whiteness(c.abs, c.diff))).collect(),
        bands: vec![],
    })
}

/// Waveforms already on the stick from an earlier sync, to skip decoding.
pub fn from_files(dat: &[u8], ext: &[u8]) -> Option<Waves> {
    let data = |file: &[u8], cc: &[u8; 4]| {
        crate::anlz::tags(file).into_iter().find(|(c, _)| c == cc).map(|(_, t)| {
            let h = u32::from_be_bytes([t[4], t[5], t[6], t[7]]) as usize;
            t[h..].to_vec()
        })
    };
    let w = Waves { preview: data(dat, b"PWAV")?, tiny: data(dat, b"PWV2").unwrap_or_default(), detail: data(ext, b"PWV3").unwrap_or_default(), bands: vec![] };
    Some(w)
}

#[cfg(test)]
mod tests {
    use super::*;

    // `compute` decodes with macOS's afconvert; other platforms decode first and use `compute_from_samples`.
    #[cfg(target_os = "macos")]
    #[test]
    fn decodes_a_wav_into_waveforms() {
        // 2 s of a 440 Hz tone, 16-bit mono, louder in the second half.
        let rate = 44100u32;
        let samples: Vec<i16> = (0..rate * 2)
            .map(|n| {
                let amp = if n < rate { 0.25 } else { 1.0 };
                ((n as f32 * 440.0 * std::f32::consts::TAU / rate as f32).sin() * amp * 32000.0) as i16
            })
            .collect();
        let mut w = b"RIFF".to_vec();
        w.extend((36 + samples.len() as u32 * 2).to_le_bytes());
        w.extend(b"WAVEfmt ");
        w.extend(16u32.to_le_bytes());
        w.extend(1u16.to_le_bytes());
        w.extend(1u16.to_le_bytes());
        w.extend(rate.to_le_bytes());
        w.extend((rate * 2).to_le_bytes());
        w.extend(2u16.to_le_bytes());
        w.extend(16u16.to_le_bytes());
        w.extend(b"data");
        w.extend((samples.len() as u32 * 2).to_le_bytes());
        for s in &samples {
            w.extend(s.to_le_bytes());
        }
        let dir = std::env::temp_dir().join(format!("cdj-export-wave-test-{}", unique()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("tone.wav");
        std::fs::write(&p, w).unwrap();
        let waves = compute(&p).expect("decoded");
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(waves.preview.len(), 400);
        assert_eq!(waves.tiny.len(), 100);
        assert!((299..=301).contains(&waves.detail.len()), "{}", waves.detail.len());
        let h = |b: u8| b & 31;
        assert_eq!(h(waves.preview[399]), 24, "loudest part fills the preview");
        assert!((5..=7).contains(&h(waves.preview[0])), "quarter level: {}", h(waves.preview[0]));
        assert!(waves.tiny.iter().all(|b| b >> 5 == 0 && *b <= 15));
    }

    #[test]
    fn waveforms_from_decoded_samples() {
        // The same 2 s tone, as the samples Windows and Linux pass in.
        let rate = 44100u32;
        let samples: Vec<f32> = (0..rate * 2)
            .map(|n| {
                let amp = if n < rate { 0.25 } else { 1.0 };
                (n as f32 * 440.0 * std::f32::consts::TAU / rate as f32).sin() * amp
            })
            .collect();
        let waves = compute_from_samples(&samples, rate).expect("waveforms");
        assert_eq!(waves.preview.len(), 400);
        assert_eq!(waves.tiny.len(), 100);
        let h = |b: u8| b & 31;
        assert_eq!(h(waves.preview[399]), 24, "loudest part fills the preview");
        assert!(h(waves.preview[0]) < h(waves.preview[399]), "the quiet half is lower");
    }

    #[test]
    fn bass_and_hats_land_in_their_bands() {
        // 1 s of 60 Hz, then 1 s of 6 kHz, at 22 050 Hz.
        let rate = 22_050u32;
        let tone = |hz: f32, n: u32| (n as f32 * hz * std::f32::consts::TAU / rate as f32).sin() * 0.8;
        let samples: Vec<f32> = (0..rate * 2).map(|n| if n < rate { tone(60.0, n) } else { tone(6_000.0, n) }).collect();
        let b = bands(&samples, rate, 300);
        assert_eq!(b.len(), 900);
        let at = |col: usize| (b[col * 3], b[col * 3 + 1], b[col * 3 + 2]); // mid, high, low
        let (mid, high, low) = at(75);
        assert!(low > 60 && low > mid * 2 && high < 10, "bass: mid {mid} high {high} low {low}");
        let (mid, high, low) = at(225);
        assert!(high > 60 && high > mid && low < 10, "hats: mid {mid} high {high} low {low}");
        assert!(b.iter().all(|v| *v as f32 <= BAND_MAX));
        let w = compute_from_samples(&samples, rate).unwrap();
        assert_eq!(w.bands.len(), w.detail.len() * 3);
        // For drawing: low, mid, high, the loudest at 255; the bass half first.
        let o = overview(&b, 10);
        assert_eq!(o.len(), 30);
        assert!(o[0] > o[2] && o[27 + 2] > o[27], "{o:?}");
        assert_eq!(*o.iter().max().unwrap(), 255);
    }
}
