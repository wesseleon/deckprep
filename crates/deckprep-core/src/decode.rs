//! Decodes any audio file Deckprep takes (MP3, AAC including HE-AAC, ALAC,
//! FLAC, WAV, AIFF) to PCM. The format is found from the content, not the
//! file name, so a ".flac" that really holds AAC still decodes.
//!
//! symphonia doesn't do HE-AAC (AAC with SBR, often with PS). On macOS such
//! files go through Core Audio (`afconvert`), which decodes them in full.
//! Elsewhere, and when that fails, the AAC-LC core of the stream is decoded:
//! HE-AAC carries a complete LC stream at half the rate, with the highs
//! rebuilt from side data. That core is enough for tempo, key, waveforms and
//! the quality checks, and a converted file keeps everything up to about a
//! quarter of the original rate.

use std::fs::File;
use std::path::Path;

use symphonia::core::audio::GenericAudioBufferRef;
use symphonia::core::codecs::audio::{AudioCodecParameters, AudioDecoderOptions};
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::{FormatOptions, TrackType};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;

/// Decoded audio, interleaved, in -1..1.
pub struct Pcm {
    pub channels: usize,
    pub rate: u32,
    pub bits: u16,
    pub samples: Vec<f32>,
}

impl Pcm {
    pub fn frames(&self) -> usize {
        self.samples.len() / self.channels.max(1)
    }
}

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

/// The hint for symphonia: what the content is, else what the name says.
fn hint(path: &Path) -> Hint {
    let mut h = Hint::new();
    let ext = crate::tags::sniff(path).map(str::to_string).or_else(|| path.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase));
    if let Some(ext) = ext {
        h.with_extension(&ext);
    }
    h
}

/// Decodes a whole file at its own rate (stereo at most).
pub fn decode(path: &Path) -> Result<Pcm, String> {
    match decode_symphonia(path, false) {
        Err(e) if e.contains("aac too complex") || e.contains("sbr") => {
            #[cfg(target_os = "macos")]
            if let Ok(pcm) = decode_core_audio(path) {
                return Ok(pcm);
            }
            decode_symphonia(path, true).map_err(|core| format!("{e} (and its AAC-LC core: {core})"))
        }
        other => other,
    }
}

/// An AAC AudioSpecificConfig, as far as picking out the core stream needs.
#[derive(Debug, PartialEq)]
struct Asc {
    object_type: u32,
    /// Index of the core sample rate (15 = written out in `rate`).
    rate_index: u32,
    rate: u32,
    channel_config: u32,
    sbr: bool,
}

const AAC_RATES: [u32; 13] = [96000, 88200, 64000, 48000, 44100, 32000, 24000, 22050, 16000, 12000, 11025, 8000, 7350];

struct Bits<'a> {
    data: &'a [u8],
    pos: usize,
}

impl Bits<'_> {
    fn read(&mut self, n: usize) -> Option<u32> {
        let mut v = 0u32;
        for _ in 0..n {
            let byte = *self.data.get(self.pos / 8)?;
            v = (v << 1) | ((byte >> (7 - self.pos % 8)) & 1) as u32;
            self.pos += 1;
        }
        Some(v)
    }
    fn object_type(&mut self) -> Option<u32> {
        let t = self.read(5)?;
        if t == 31 { Some(32 + self.read(6)?) } else { Some(t) }
    }
    fn rate(&mut self) -> Option<(u32, u32)> {
        let i = self.read(4)?;
        if i == 15 { Some((15, self.read(24)?)) } else { Some((i, *AAC_RATES.get(i as usize)?)) }
    }
}

fn parse_asc(data: &[u8]) -> Option<Asc> {
    let mut b = Bits { data, pos: 0 };
    let mut object_type = b.object_type()?;
    let (rate_index, rate) = b.rate()?;
    let channel_config = b.read(4)?;
    // 5 = SBR, 29 = PS: explicit signalling, the core type follows.
    let sbr = object_type == 5 || object_type == 29;
    if sbr {
        b.rate()?;
        object_type = b.object_type()?;
    }
    let mut asc = Asc { object_type, rate_index, rate, channel_config, sbr };
    if object_type == 2 && !sbr {
        // GASpecificConfig, then maybe a sync extension that signals SBR
        // backward-compatibly (as Core Audio writes it).
        b.read(1)?;
        if b.read(1)? == 1 {
            b.read(14)?;
        }
        b.read(1)?;
        if b.read(11) == Some(0x2B7) && b.object_type() == Some(5) && b.read(1) == Some(1) {
            asc.sbr = true;
        }
    }
    Some(asc)
}

/// A plain AAC-LC config for the core of `asc`.
fn lc_config(asc: &Asc) -> Option<Vec<u8>> {
    if asc.rate_index == 15 || asc.channel_config == 0 || asc.channel_config > 2 {
        return None;
    }
    // object type (5) | rate index (4) | channel config (4) | GASpecificConfig: 3 zero bits.
    let v: u16 = (2 << 11) | ((asc.rate_index as u16) << 7) | ((asc.channel_config as u16) << 3);
    Some(v.to_be_bytes().to_vec())
}

/// Is the file HE-AAC (AAC with SBR)? Players decode only its AAC-LC core:
/// half the rate, the highs gone.
pub fn is_he_aac(path: &Path) -> bool {
    let Ok(file) = File::open(path) else { return false };
    let mss = MediaSourceStream::new(Box::new(file), Default::default());
    let Ok(format) = symphonia::default::get_probe().probe(&hint(path), mss, FormatOptions::default(), MetadataOptions::default()) else {
        return false;
    };
    let Some(params) = format.default_track(TrackType::Audio).and_then(|t| t.codec_params.as_ref()).and_then(|p| p.audio()) else {
        return false;
    };
    params.codec == symphonia::core::codecs::audio::well_known::CODEC_ID_AAC
        && params.extra_data.as_deref().and_then(parse_asc).map(|a| a.sbr).unwrap_or(false)
}

/// Rewrites HE-AAC parameters to decode the AAC-LC core only.
fn core_params(params: &AudioCodecParameters) -> Result<AudioCodecParameters, String> {
    let extra = params.extra_data.as_deref().ok_or("no AAC config")?;
    let asc = parse_asc(extra).ok_or("unreadable AAC config")?;
    if asc.object_type != 2 {
        return Err(format!("AAC object type {} isn't AAC-LC", asc.object_type));
    }
    let lc = lc_config(&asc).ok_or("unsupported AAC channel layout")?;
    let mut p = params.clone();
    p.with_extra_data(lc.into_boxed_slice()).with_sample_rate(asc.rate);
    Ok(p)
}

fn decode_symphonia(path: &Path, aac_core: bool) -> Result<Pcm, String> {
    let mss = MediaSourceStream::new(Box::new(File::open(path).map_err(err)?), Default::default());
    let mut format = symphonia::default::get_probe()
        .probe(&hint(path), mss, FormatOptions::default(), MetadataOptions::default())
        .map_err(|e| format!("Can't read the audio: {e}"))?;
    let track = format.default_track(TrackType::Audio).ok_or("No audio in the file")?;
    let id = track.id;
    let mut params = track.codec_params.as_ref().and_then(|p| p.audio()).ok_or("No audio in the file")?.clone();
    if aac_core {
        params = core_params(&params)?;
    }
    let rate = params.sample_rate.ok_or("Unknown sample rate")?;
    let bits = params.bits_per_sample.map(|b| b as u16).unwrap_or(16);
    let mut decoder = symphonia::default::get_codecs().make_audio_decoder(&params, &AudioDecoderOptions::default()).map_err(err)?;
    let mut out = Vec::new();
    let mut channels = 0usize;
    let mut buf: Vec<f32> = Vec::new();
    loop {
        let packet = match format.next_packet() {
            Ok(Some(p)) => p,
            Ok(None) => break,
            Err(e) => return Err(err(e)),
        };
        if packet.track_id != id {
            continue;
        }
        let decoded: GenericAudioBufferRef = match decoder.decode(&packet) {
            Ok(b) => b,
            Err(symphonia::core::errors::Error::DecodeError(_)) => continue,
            Err(e) => return Err(err(e)),
        };
        let ch = decoded.num_planes().max(1);
        if channels == 0 {
            channels = ch.min(2);
        }
        buf.resize(decoded.samples_interleaved(), 0.0);
        decoded.copy_to_slice_interleaved(&mut buf);
        for f in buf.chunks_exact(ch) {
            out.push(f[0]);
            if channels == 2 {
                out.push(if ch > 1 { f[1] } else { f[0] });
            }
        }
    }
    if out.is_empty() {
        return Err("The file holds no audio".into());
    }
    Ok(Pcm { channels: channels.max(1), rate, bits, samples: out })
}

/// Core Audio decodes HE-AAC in full; `afconvert` ships with every Mac.
#[cfg(target_os = "macos")]
fn decode_core_audio(path: &Path) -> Result<Pcm, String> {
    let tmp = std::env::temp_dir().join(format!("deckprep-decode-{}-{}.wav", std::process::id(), uuid::Uuid::new_v4()));
    let status = std::process::Command::new("/usr/bin/afconvert")
        .arg("-f").arg("WAVE").arg("-d").arg("LEF32")
        .arg(path).arg(&tmp)
        .stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null())
        .status()
        .map_err(err)?;
    let result = if status.success() { read_float_wav(&tmp) } else { Err("afconvert couldn't decode the file".into()) };
    let _ = std::fs::remove_file(&tmp);
    result
}

#[cfg(target_os = "macos")]
fn read_float_wav(path: &Path) -> Result<Pcm, String> {
    let mut r = hound::WavReader::open(path).map_err(err)?;
    let spec = r.spec();
    let ch = spec.channels.max(1) as usize;
    let all: Vec<f32> = r.samples::<f32>().collect::<Result<_, _>>().map_err(err)?;
    let channels = ch.min(2);
    let mut samples = Vec::with_capacity(all.len() / ch * channels);
    for f in all.chunks_exact(ch) {
        samples.push(f[0]);
        if channels == 2 {
            samples.push(f[1]);
        }
    }
    if samples.is_empty() {
        return Err("The file holds no audio".into());
    }
    Ok(Pcm { channels, rate: spec.sample_rate, bits: 16, samples })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn asc_he_aac() {
        // HE-AAC v1, explicit: type 5, 22.05 kHz core, stereo, 44.1 kHz out, core type 2.
        // 00101 0111 0010 0100 00010 ... = 0x2B 0x92 0x08 0x00
        let asc = parse_asc(&[0x2B, 0x92, 0x08, 0x00]).unwrap();
        assert_eq!(asc, Asc { object_type: 2, rate_index: 7, rate: 22050, channel_config: 2, sbr: true });
        assert_eq!(lc_config(&asc).unwrap(), vec![0x13, 0x90]);
        // Plain LC 44.1 kHz stereo.
        assert_eq!(parse_asc(&[0x12, 0x10]).unwrap(), Asc { object_type: 2, rate_index: 4, rate: 44100, channel_config: 2, sbr: false });
        // LC 22.05 kHz stereo with an SBR sync extension (Core Audio's way).
        assert!(parse_asc(&[0x13, 0x90, 0x56, 0xE5, 0xA0]).unwrap().sbr);
    }

    /// A real HE-AAC file, encoded by Core Audio and named .flac: it decodes
    /// both through Core Audio and through its LC core.
    #[cfg(target_os = "macos")]
    #[test]
    fn he_aac_named_flac() {
        let dir = crate::testutil::dir("he-aac");
        let wav = dir.join("src.wav");
        crate::testutil::wav(&wav, 3.0, 44100);
        let m4a = dir.join("Kuliki - Locked club.flac");
        let ok = std::process::Command::new("/usr/bin/afconvert")
            .args(["-f", "m4af", "-d", "aach"])
            .arg(&wav).arg(&m4a)
            .status().map(|s| s.success()).unwrap_or(false);
        if !ok {
            eprintln!("afconvert can't write HE-AAC here; skipped");
            return;
        }
        // Core Audio signals SBR backward-compatibly (an LC config with a sync
        // extension), which symphonia plays as LC. Other encoders write it
        // explicitly (object type 5), which symphonia refuses: rewrite the
        // config that way, same length, so the file is like the one that failed.
        let mut bytes = std::fs::read(&m4a).unwrap();
        let at = bytes.windows(5).position(|w| w == [0x13, 0x90, 0x56, 0xE5, 0xA0]).expect("an HE-AAC config");
        bytes[at..at + 5].copy_from_slice(&[0x2B, 0x92, 0x08, 0x00, 0x00]);
        std::fs::write(&m4a, bytes).unwrap();
        assert!(is_he_aac(&m4a), "explicit signalling is seen");
        assert_eq!(crate::tags::sniff(&m4a), Some("m4a"));
        assert!(is_he_aac(&m4a), "backward-compatible signalling is seen");
        let e = decode_symphonia(&m4a, false).err().unwrap_or_default();
        assert!(e.contains("too complex"), "symphonia alone can't: {e}");
        let full = decode(&m4a).unwrap();
        assert!((full.frames() as f64 / full.rate as f64 - 3.0).abs() < 0.2, "{} frames at {}", full.frames(), full.rate);
        let core = decode_symphonia(&m4a, true).unwrap();
        assert!((core.frames() as f64 / core.rate as f64 - 3.0).abs() < 0.2, "core: {} frames at {}", core.frames(), core.rate);
        assert!(core.samples.iter().any(|s| s.abs() > 0.05), "the core holds the audio");
        // Tags and analysis take it too.
        let info = crate::tags::read(&m4a).unwrap().info;
        assert_eq!(info.format, "aac");
        let a = crate::analyze::analyze(&m4a, &dir.join("cache"), Default::default()).unwrap();
        assert!(a.duration > 2.5);
        assert!(a.issues.iter().any(|i| i.kind == "heAac"), "{:?}", a.issues);
    }
}
