//! Makes a demo library for screenshots and trying Deckprep out: short tracks
//! synthesised here (kick, hats, bass and chords in a set key and tempo),
//! with made-up artists, generated covers, and a few planted problems (a
//! "FLAC" made from an MP3, clipping, mono, missing tags) so every view has
//! something to show. Nothing comes from anyone's real music.
//!
//! cargo run --release -p deckprep-core --example demo_library -- /path/to/folder

use deckprep_core::convert::{self, Format, Target};
use deckprep_core::keys::Notation;
use deckprep_core::model::Tags;
use std::f32::consts::{PI, TAU};
use std::path::Path;

const RATE: u32 = 44_100;

#[derive(Clone, Copy, PartialEq)]
enum Style {
    House,
    Techno,
    DrumAndBass,
    Disco,
}

#[derive(Clone, Copy, Default)]
struct Flaw {
    fake_lossless: bool,
    clipped: bool,
    mono: bool,
    no_tags: bool,
    no_genre: bool,
    no_cover: bool,
}

struct Song {
    artist: &'static str,
    title: &'static str,
    album: &'static str,
    style: Style,
    bpm: f32,
    /// MIDI root note of the key (57 = A), minor or major.
    root: u8,
    minor: bool,
    year: u16,
    format: Format,
    /// 0.3 (calm) … 1.0 (peak time): level, brightness and drive.
    drive: f32,
    hue: f32,
    flaw: Flaw,
}

fn songs() -> Vec<Song> {
    use Format::*;
    use Style::*;
    let f = Flaw::default();
    vec![
        Song { artist: "Nadia Vell", title: "Low Tide Signals", album: "Harbour Lights", style: House, bpm: 122.0, root: 57, minor: true, year: 2023, format: Flac, drive: 0.6, hue: 0.55, flaw: f },
        Song { artist: "Nadia Vell", title: "Paper Moons", album: "Harbour Lights", style: House, bpm: 122.0, root: 60, minor: false, year: 2023, format: Flac, drive: 0.55, hue: 0.58, flaw: f },
        Song { artist: "Okon & Reyes", title: "Brass Hour", album: "Brass Hour EP", style: House, bpm: 124.0, root: 62, minor: true, year: 2021, format: Mp3, drive: 0.7, hue: 0.08, flaw: Flaw { no_genre: true, ..f } },
        Song { artist: "okon & reyes", title: "Late Shift", album: "Brass Hour EP", style: House, bpm: 124.0, root: 65, minor: false, year: 2021, format: Mp3, drive: 0.72, hue: 0.1, flaw: f },
        Song { artist: "The Glasshouse Choir", title: "Sunday Service", album: "Hymns for Night Buses", style: Disco, bpm: 118.0, root: 64, minor: false, year: 1998, format: Aiff, drive: 0.5, hue: 0.95, flaw: f },
        Song { artist: "Marisol Dune", title: "Velvet Static", album: "Velvet Static", style: Disco, bpm: 112.0, root: 55, minor: false, year: 1983, format: Mp3, drive: 0.42, hue: 0.83, flaw: Flaw { mono: true, ..f } },
        Song { artist: "Marisol Dune", title: "Neon Rain", album: "Velvet Static", style: Disco, bpm: 114.0, root: 59, minor: true, year: 1984, format: Flac, drive: 0.46, hue: 0.8, flaw: Flaw { fake_lossless: true, ..f } },
        Song { artist: "KRSNA Unit", title: "Concrete Garden", album: "Concrete Garden", style: Techno, bpm: 132.0, root: 52, minor: true, year: 2024, format: Wav, drive: 0.9, hue: 0.0, flaw: f },
        Song { artist: "KRSNA Unit", title: "Pressure System", album: "Concrete Garden", style: Techno, bpm: 132.0, root: 53, minor: true, year: 2024, format: Wav, drive: 0.95, hue: 0.02, flaw: Flaw { clipped: true, ..f } },
        Song { artist: "Halden", title: "Iron Lung", album: "Monolith", style: Techno, bpm: 130.0, root: 50, minor: true, year: 2019, format: Flac, drive: 0.85, hue: 0.62, flaw: f },
        Song { artist: "Halden", title: "Monolith (Dub)", album: "Monolith", style: Techno, bpm: 130.0, root: 50, minor: true, year: 2019, format: Mp3, drive: 0.8, hue: 0.65, flaw: Flaw { no_cover: true, ..f } },
        Song { artist: "Sable Cartel ft Miro", title: "Afterimage", album: "Afterimage", style: DrumAndBass, bpm: 174.0, root: 54, minor: true, year: 2022, format: Flac, drive: 0.88, hue: 0.33, flaw: f },
        Song { artist: "Sable Cartel", title: "Undertow", album: "Afterimage", style: DrumAndBass, bpm: 174.0, root: 56, minor: true, year: 2022, format: Mp3, drive: 0.92, hue: 0.3, flaw: f },
        Song { artist: "Juno Park", title: "Glass Bridges", album: "Glass Bridges", style: DrumAndBass, bpm: 172.0, root: 61, minor: false, year: 2017, format: Flac, drive: 0.75, hue: 0.45, flaw: f },
        Song { artist: "Teo Marchetti", title: "Golden Hour Drive", album: "Coastline", style: House, bpm: 120.0, root: 58, minor: false, year: 2015, format: Mp3, drive: 0.5, hue: 0.12, flaw: Flaw { no_tags: true, ..f } },
        Song { artist: "Teo Marchetti", title: "Coastline", album: "Coastline", style: House, bpm: 120.0, root: 63, minor: true, year: 2015, format: Flac, drive: 0.52, hue: 0.15, flaw: f },
    ]
}

fn genre(s: Style) -> &'static str {
    match s {
        Style::House => "Deep House",
        Style::Techno => "Techno",
        Style::DrumAndBass => "Drum & Bass",
        Style::Disco => "Disco",
    }
}

fn folder(s: Style) -> &'static str {
    match s {
        Style::House => "House",
        Style::Techno => "Techno",
        Style::DrumAndBass => "Drum & Bass",
        Style::Disco => "Disco",
    }
}

fn midi_hz(n: f32) -> f32 {
    440.0 * 2f32.powf((n - 69.0) / 12.0)
}

/// A small, repeatable noise source.
struct Rng(u32);
impl Rng {
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0 as f32 / u32::MAX as f32 * 2.0 - 1.0
    }
}

/// About 80 seconds: 8 bars intro, 16 bars full, 8 bars breakdown, 16 bars full, 8 bars outro.
/// `stretch` makes every section that many times longer, for club-length tracks.
fn render(s: &Song, stretch: usize) -> (Vec<f32>, Vec<f32>) {
    let beat = 60.0 / s.bpm;
    let bars = 56 * stretch;
    let n = (bars as f32 * 4.0 * beat * RATE as f32) as usize;
    let (mut l, mut r) = (vec![0f32; n], vec![0f32; n]);
    let mut rng = Rng(0x9E37_79B9 ^ (s.bpm as u32 * 7919 + s.root as u32));
    let third = if s.minor { 3.0 } else { 4.0 };
    let chord = [s.root as f32 + 12.0, s.root as f32 + 12.0 + third, s.root as f32 + 19.0];
    let (mut lp_l, mut lp_r) = (0f32, 0f32);
    for i in 0..n {
        let t = i as f32 / RATE as f32;
        let b = t / beat;
        let bar = (b / 4.0) as usize / stretch;
        let section_full = (8..24).contains(&bar) || (32..48).contains(&bar);
        let breakdown = (24..32).contains(&bar);
        let in_beat = b.fract() * beat;
        let mut drums = 0f32;
        let kick_on = !breakdown;
        // Kick: four to the floor, or a two-step break for drum & bass.
        let kick_at = match s.style {
            Style::DrumAndBass => {
                let pos = (b % 4.0) as f32;
                [0.0f32, 2.5].iter().map(|k| pos - k).filter(|d| *d >= 0.0).fold(f32::MAX, f32::min) * beat
            }
            _ => in_beat,
        };
        if kick_on && kick_at < 0.4 {
            let f = 45.0 + 110.0 * (-kick_at * 30.0).exp();
            drums += (TAU * f * kick_at).sin() * (-kick_at * 9.0).exp() * 0.9;
        }
        // Snare on 2 and 4 (drum & bass: on the backbeat of each bar).
        let snare_at = match s.style {
            Style::DrumAndBass => ((b % 4.0) - 1.0).rem_euclid(2.0) * beat,
            Style::Techno => 9.0,
            _ => ((b % 2.0) - 1.0).rem_euclid(2.0) * beat,
        };
        if snare_at < 0.2 && bar >= 4 {
            drums += rng.next() * (-snare_at * 22.0).exp() * 0.35 * (0.5 + s.drive);
        }
        // Hats on the offbeat: bright noise.
        let hat_at = ((b + 0.5).fract()) * beat;
        let hat = if hat_at < 0.06 && bar >= 2 { rng.next() * (-hat_at * 70.0).exp() * 0.22 * s.drive } else { 0.0 };
        // Bass: root on the offbeats, octave jumps for drive.
        let mut bass = 0f32;
        if section_full {
            let step = (b * 2.0) as usize % 8;
            let note = s.root as f32 - 12.0 + if step == 6 { 12.0 } else { 0.0 };
            let at = ((b * 2.0).fract()) * beat / 2.0;
            if (b * 2.0) as usize % 2 == 1 || s.style == Style::DrumAndBass {
                bass = (TAU * midi_hz(note) * t).sin() * (-at * 6.0).exp() * 0.45;
            }
        }
        // Pad: the chord, swelling in the breakdown.
        let swell = if breakdown { 0.32 } else if section_full { 0.14 } else { 0.09 };
        let pad: f32 = chord.iter().enumerate().map(|(k, n)| (TAU * midi_hz(*n) * t + k as f32).sin()).sum::<f32>() * swell / 3.0 * (0.8 + 0.2 * (TAU * t / (beat * 16.0)).sin());
        let pan = (TAU * t * 0.11).sin() * 0.3;
        let level = 0.55 + 0.45 * s.drive;
        let mono = (drums + bass) * level;
        lp_l += 0.08 * (pad * (1.0 - pan) - lp_l);
        lp_r += 0.08 * (pad * (1.0 + pan) - lp_r);
        l[i] = mono + hat * (1.0 + pan) + pad * (1.0 - pan) * 0.7 + lp_l * 0.3;
        r[i] = mono + hat * (1.0 - pan) + pad * (1.0 + pan) * 0.7 + lp_r * 0.3;
    }
    // Fade the very ends so nothing clicks.
    let fade = (RATE as usize) / 20;
    for i in 0..fade.min(n) {
        let g = i as f32 / fade as f32;
        l[i] *= g;
        r[i] *= g;
        l[n - 1 - i] *= g;
        r[n - 1 - i] *= g;
    }
    // Master: normalise, then push into the limiter for loud styles (or past it, for the clipped one).
    let peak = l.iter().chain(&r).fold(0f32, |m, v| m.max(v.abs())).max(1e-6);
    let gain = if s.flaw.clipped { 1.9 } else { 0.5 + 0.45 * s.drive } / peak;
    for v in l.iter_mut().chain(r.iter_mut()) {
        let x = *v * gain;
        *v = if s.flaw.clipped { x.clamp(-1.0, 1.0) } else { x.tanh() * 0.98 };
    }
    if s.flaw.mono {
        for i in 0..n {
            let m = (l[i] + r[i]) * 0.5;
            l[i] = m;
            r[i] = m;
        }
    }
    if s.flaw.fake_lossless {
        brickwall(&mut l, 16_000.0);
        brickwall(&mut r, 16_000.0);
    }
    (l, r)
}

/// Removes everything above `cut` Hz, as an MP3 encoder's low-pass does (overlap-add, Hann windows).
fn brickwall(x: &mut [f32], cut: f32) {
    const N: usize = 4096;
    let mut planner = rustfft::FftPlanner::<f32>::new();
    let (fwd, inv) = (planner.plan_fft_forward(N), planner.plan_fft_inverse(N));
    let win: Vec<f32> = (0..N).map(|i| 0.5 - 0.5 * (TAU * i as f32 / N as f32).cos()).collect();
    let mut out = vec![0f32; x.len() + N];
    let mut start = 0;
    while start < x.len() {
        let mut buf: Vec<rustfft::num_complex::Complex32> = (0..N).map(|i| rustfft::num_complex::Complex32::new(x.get(start + i).copied().unwrap_or(0.0) * win[i], 0.0)).collect();
        fwd.process(&mut buf);
        for (k, c) in buf.iter_mut().enumerate() {
            let hz = k.min(N - k) as f32 * RATE as f32 / N as f32;
            if hz > cut {
                *c = rustfft::num_complex::Complex32::new(0.0, 0.0);
            }
        }
        inv.process(&mut buf);
        for (i, c) in buf.iter().enumerate() {
            out[start + i] += c.re / N as f32;
        }
        start += N / 2;
    }
    x.copy_from_slice(&out[..x.len()]);
}

/// A 600 px cover: a two-tone gradient with rings, from the song's hue.
fn cover(s: &Song) -> Vec<u8> {
    let size = 600u32;
    let hsv = |h: f32, sat: f32, v: f32| {
        let i = (h * 6.0).floor();
        let f = h * 6.0 - i;
        let (p, q, t) = (v * (1.0 - sat), v * (1.0 - f * sat), v * (1.0 - (1.0 - f) * sat));
        let (r, g, b) = match (i as i32).rem_euclid(6) {
            0 => (v, t, p),
            1 => (q, v, p),
            2 => (p, v, t),
            3 => (p, q, v),
            4 => (t, p, v),
            _ => (v, p, q),
        };
        [(r * 255.0) as u8, (g * 255.0) as u8, (b * 255.0) as u8]
    };
    let img = image::RgbImage::from_fn(size, size, |x, y| {
        let (fx, fy) = (x as f32 / size as f32, y as f32 / size as f32);
        let (dx, dy) = (fx - 0.62, fy - 0.42);
        let d = (dx * dx + dy * dy).sqrt();
        let ring = ((d * 22.0 - s.bpm / 30.0) * PI).sin().abs().powf(18.0) * 0.25;
        let glow = (1.0 - d * 1.6).max(0.0);
        let h = (s.hue + fy * 0.08 + glow * 0.05).fract();
        let v = (0.22 + 0.55 * glow + ring).min(1.0);
        image::Rgb(hsv(h, 0.75 - glow * 0.3, v))
    });
    let mut out = std::io::Cursor::new(vec![]);
    image::DynamicImage::ImageRgb8(img).write_to(&mut out, image::ImageFormat::Jpeg).unwrap();
    out.into_inner()
}

fn main() -> Result<(), String> {
    let root = std::env::args().nth(1).ok_or("Give a folder to make the demo library in.")?;
    let root = Path::new(&root);
    // `--long` makes tracks about four minutes long, so a set planned from them fills more than one chapter.
    let stretch = if std::env::args().any(|a| a == "--long") { 3 } else { 1 };
    std::fs::create_dir_all(root).map_err(|e| e.to_string())?;
    let tmp = root.join(".demo-tmp.wav");
    for s in songs() {
        let (l, r) = render(&s, stretch);
        let spec = hound::WavSpec { channels: 2, sample_rate: RATE, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
        let mut w = hound::WavWriter::create(&tmp, spec).map_err(|e| e.to_string())?;
        for (a, b) in l.iter().zip(&r) {
            w.write_sample((a * 32_767.0) as i16).map_err(|e| e.to_string())?;
            w.write_sample((b * 32_767.0) as i16).map_err(|e| e.to_string())?;
        }
        w.finalize().map_err(|e| e.to_string())?;
        let ext = s.format.extension().unwrap_or("wav");
        let dir = root.join(folder(s.style));
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let name = if s.flaw.no_tags { format!("{} - {}.{ext}", s.artist.to_lowercase().replace(' ', "_"), s.title.to_lowercase().replace(' ', "_")) } else { format!("{} - {}.{ext}", s.artist, s.title) };
        let dst = dir.join(&name);
        if s.format == Format::Wav {
            std::fs::rename(&tmp, &dst).map_err(|e| e.to_string())?;
        } else {
            let opts = convert::Options { format: s.format, ..Default::default() };
            convert::convert(&tmp, &dst, Target { format: s.format, bit_depth: 16, sample_rate: RATE }, &opts)?;
        }
        if !s.flaw.no_tags && s.format != Format::Wav {
            let tags = Tags {
                title: s.title.into(),
                artist: s.artist.into(),
                album: s.album.into(),
                album_artist: s.artist.split(" ft ").next().unwrap_or(s.artist).into(),
                genre: if s.flaw.no_genre { String::new() } else { genre(s.style).into() },
                year: Some(s.year),
                label: "Demo Records".into(),
                ..Default::default()
            };
            let art = (!s.flaw.no_cover).then(|| cover(&s));
            deckprep_core::tags::write(&dst, &tags, art.as_deref(), Notation::Camelot)?;
        }
        println!("{}", dst.display());
    }
    let _ = std::fs::remove_file(&tmp);
    Ok(())
}
