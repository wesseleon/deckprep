//! Converts tracks to one output format (FLAC, WAV, AIFF or MP3) with a set
//! bit depth and sample rate, so a stick holds one uniform kind of file.
//!
//! Lossy files (MP3, AAC) are left alone by default: turning them into FLAC
//! or WAV only makes them bigger, it can't bring back what was lost.

use std::fs::File;
use std::io::Write;
use std::path::Path;
use std::sync::{Condvar, Mutex};

use symphonia::core::audio::GenericAudioBufferRef;
use symphonia::core::codecs::audio::AudioDecoderOptions;
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::{FormatOptions, TrackType};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;

use crate::model::AudioInfo;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Format {
    /// Leave every file in its own format.
    #[default]
    Keep,
    Flac,
    Wav,
    Aiff,
    Mp3,
}

impl Format {
    pub fn extension(self) -> Option<&'static str> {
        match self {
            Format::Keep => None,
            Format::Flac => Some("flac"),
            Format::Wav => Some("wav"),
            Format::Aiff => Some("aiff"),
            Format::Mp3 => Some("mp3"),
        }
    }
    fn of(format: &str) -> Format {
        match format {
            "flac" => Format::Flac,
            "wav" => Format::Wav,
            "aiff" => Format::Aiff,
            "mp3" => Format::Mp3,
            _ => Format::Keep,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Mp3Quality {
    #[default]
    Cbr320,
    Cbr256,
    Cbr192,
    /// LAME -V0, about 245 kbps.
    V0,
    /// LAME -V2, about 190 kbps.
    V2,
}

#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Options {
    pub format: Format,
    /// 16 or 24. None keeps the source's depth (at most 24).
    pub bit_depth: Option<u16>,
    /// None keeps the source's rate.
    pub sample_rate: Option<u32>,
    pub mp3: Mp3Quality,
    /// Also convert lossy sources (MP3, AAC) to the chosen format.
    pub convert_lossy: bool,
}

impl Default for Options {
    fn default() -> Self {
        Options { format: Format::Keep, bit_depth: None, sample_rate: None, mp3: Mp3Quality::Cbr320, convert_lossy: false }
    }
}

/// What a file will be converted to.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Target {
    pub format: Format,
    pub bit_depth: u16,
    pub sample_rate: u32,
}

impl Target {
    pub fn extension(&self) -> &'static str {
        self.format.extension().unwrap_or("flac")
    }
}

/// MP3 carries 32, 44.1 or 48 kHz; anything else goes to the nearest of 44.1 / 48.
fn mp3_rate(rate: u32) -> u32 {
    match rate {
        32000 | 44100 | 48000 => rate,
        r if r % 11025 == 0 => 44100,
        _ => 48000,
    }
}

/// Decides whether (and to what) a file is converted. None = keep as is.
pub fn plan(info: &AudioInfo, opts: &Options) -> Option<Target> {
    let src = Format::of(&info.format);
    let fmt = if opts.format == Format::Keep {
        // Keep the format, but a lossless file can still get a new depth or rate.
        if !info.lossless || src == Format::Keep || (opts.bit_depth.is_none() && opts.sample_rate.is_none()) {
            return None;
        }
        src
    } else {
        opts.format
    };
    if !info.lossless && !opts.convert_lossy {
        return None;
    }
    if !info.lossless && src == fmt {
        return None; // MP3 → MP3 only loses more
    }
    if info.format.is_empty() {
        return None;
    }
    let src_bits = if info.bit_depth > 0 { info.bit_depth } else { 16 };
    let src_rate = if info.sample_rate > 0 { info.sample_rate } else { 44100 };
    let mut bits = opts.bit_depth.unwrap_or(if info.lossless { src_bits.min(24) } else { 16 });
    if bits != 16 && bits != 24 {
        bits = if bits > 16 { 24 } else { 16 };
    }
    let mut rate = opts.sample_rate.unwrap_or(src_rate);
    if fmt == Format::Mp3 {
        rate = mp3_rate(rate);
        bits = 16;
    }
    let target = Target { format: fmt, bit_depth: bits, sample_rate: rate };
    let same = src == fmt && (fmt == Format::Mp3 || (src_bits == bits && src_rate == rate));
    if same {
        None
    } else {
        Some(target)
    }
}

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

/// Decodes a whole file at its own rate (stereo at most).
pub fn decode(path: &Path) -> Result<Pcm, String> {
    let mss = MediaSourceStream::new(Box::new(File::open(path).map_err(err)?), Default::default());
    let mut format = symphonia::default::get_probe()
        .probe(&Hint::new(), mss, FormatOptions::default(), MetadataOptions::default())
        .map_err(|e| format!("Can't read the audio: {e}"))?;
    let track = format.default_track(TrackType::Audio).ok_or("No audio in the file")?;
    let id = track.id;
    let params = track.codec_params.as_ref().and_then(|p| p.audio()).ok_or("No audio in the file")?.clone();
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

/// High-quality sample rate conversion.
fn resample(pcm: Pcm, to: u32) -> Result<Pcm, String> {
    use rubato::audioadapter_buffers::direct::InterleavedSlice;
    use rubato::{Fft, FixedSync, Resampler};
    if pcm.rate == to {
        return Ok(pcm);
    }
    let frames = pcm.frames();
    let input = InterleavedSlice::new(&pcm.samples, pcm.channels, frames).map_err(err)?;
    let mut r = Fft::<f32>::new(pcm.rate as usize, to as usize, 4096, pcm.channels, FixedSync::Input).map_err(err)?;
    let out = r.process_all(&input, frames, None).map_err(err)?;
    Ok(Pcm { channels: pcm.channels, rate: to, bits: pcm.bits, samples: out.take_data() })
}

/// Float → integers at `bits`, with TPDF dither when the depth goes down.
fn quantize(samples: &[f32], bits: u16, dither: bool) -> Vec<i32> {
    let max = ((1i64 << (bits - 1)) - 1) as f32;
    let mut seed: u32 = 0x9E37_79B9;
    let mut rand = move || {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        seed as f32 / u32::MAX as f32
    };
    samples
        .iter()
        .map(|s| {
            let d = if dither { rand() - rand() } else { 0.0 };
            (s * max + d).round().clamp(-max - 1.0, max) as i32
        })
        .collect()
}

fn encode_flac(path: &Path, pcm: &Pcm, ints: &[i32], bits: u16) -> Result<(), String> {
    use flacenc::component::BitRepr;
    use flacenc::error::Verify;
    let config = flacenc::config::Encoder::default().into_verified().map_err(|e| format!("{e:?}"))?;
    let source = flacenc::source::MemSource::from_samples(ints, pcm.channels, bits as usize, pcm.rate as usize);
    let stream = flacenc::encode_with_fixed_block_size(&config, source, config.block_size).map_err(|e| format!("FLAC: {e:?}"))?;
    let mut sink = flacenc::bitsink::ByteSink::new();
    stream.write(&mut sink).map_err(|e| format!("FLAC: {e:?}"))?;
    let mut bytes = sink.as_slice().to_vec();
    // flacenc counts the short last block as the minimum block size. The
    // spec leaves the last block out; readers then take the stream for a
    // variable-block one and lose their place. Min = max for a fixed stream.
    if bytes.len() > 12 && &bytes[..4] == b"fLaC" {
        let max = [bytes[10], bytes[11]];
        bytes[8..10].copy_from_slice(&max);
    }
    std::fs::write(path, bytes).map_err(err)
}

fn encode_wav(path: &Path, pcm: &Pcm, ints: &[i32], bits: u16) -> Result<(), String> {
    let spec = hound::WavSpec {
        channels: pcm.channels as u16,
        sample_rate: pcm.rate,
        bits_per_sample: bits,
        sample_format: hound::SampleFormat::Int,
    };
    let mut w = hound::WavWriter::create(path, spec).map_err(err)?;
    for s in ints {
        if bits == 16 {
            w.write_sample(*s as i16).map_err(err)?;
        } else {
            w.write_sample(*s).map_err(err)?;
        }
    }
    w.finalize().map_err(err)
}

/// An integer as an 80-bit IEEE extended float, as AIFF wants its sample rate.
fn extended(rate: u32) -> [u8; 10] {
    let m = rate as u64;
    let shift = m.leading_zeros();
    let exp = (16383 + 63 - shift) as u16;
    let mant = m << shift;
    let mut b = [0u8; 10];
    b[..2].copy_from_slice(&exp.to_be_bytes());
    b[2..].copy_from_slice(&mant.to_be_bytes());
    b
}

fn encode_aiff(path: &Path, pcm: &Pcm, ints: &[i32], bits: u16) -> Result<(), String> {
    let bytes_per = (bits / 8) as usize;
    let data_len = ints.len() * bytes_per;
    let mut out = Vec::with_capacity(data_len + 64);
    out.extend_from_slice(b"FORM");
    out.extend_from_slice(&((4 + 26 + 16 + data_len) as u32).to_be_bytes());
    out.extend_from_slice(b"AIFF");
    out.extend_from_slice(b"COMM");
    out.extend_from_slice(&18u32.to_be_bytes());
    out.extend_from_slice(&(pcm.channels as u16).to_be_bytes());
    out.extend_from_slice(&(pcm.frames() as u32).to_be_bytes());
    out.extend_from_slice(&bits.to_be_bytes());
    out.extend_from_slice(&extended(pcm.rate));
    out.extend_from_slice(b"SSND");
    out.extend_from_slice(&((8 + data_len) as u32).to_be_bytes());
    out.extend_from_slice(&[0u8; 8]);
    for s in ints {
        let b = s.to_be_bytes();
        out.extend_from_slice(&b[4 - bytes_per..]);
    }
    std::fs::write(path, out).map_err(err)
}

fn encode_mp3(path: &Path, pcm: &Pcm, quality: Mp3Quality) -> Result<(), String> {
    use mp3lame_encoder::{Bitrate, Builder, DualPcm, FlushNoGap, MonoPcm, Quality, VbrMode};
    let e = |e: mp3lame_encoder::BuildError| format!("MP3: {e:?}");
    let mut b = Builder::new().ok_or("MP3 encoder unavailable")?;
    b.set_num_channels(pcm.channels as u8).map_err(e)?;
    b.set_sample_rate(pcm.rate).map_err(e)?;
    b.set_quality(Quality::NearBest).map_err(e)?;
    match quality {
        Mp3Quality::Cbr320 | Mp3Quality::Cbr256 | Mp3Quality::Cbr192 => {
            b.set_vbr_mode(VbrMode::Off).map_err(e)?;
            b.set_brate(match quality {
                Mp3Quality::Cbr320 => Bitrate::Kbps320,
                Mp3Quality::Cbr256 => Bitrate::Kbps256,
                _ => Bitrate::Kbps192,
            })
            .map_err(e)?;
        }
        Mp3Quality::V0 | Mp3Quality::V2 => {
            b.set_vbr_mode(VbrMode::Mtrh).map_err(e)?;
            b.set_vbr_quality(if quality == Mp3Quality::V0 { Quality::Best } else { Quality::NearBest }).map_err(e)?;
        }
    }
    b.set_to_write_vbr_tag(true).map_err(e)?;
    let mut enc = b.build().map_err(e)?;
    let mut out: Vec<u8> = Vec::new();
    let me = |e: mp3lame_encoder::EncodeError| format!("MP3: {e:?}");
    const CHUNK: usize = 1152 * 32;
    if pcm.channels == 2 {
        let (mut l, mut r) = (Vec::with_capacity(CHUNK), Vec::with_capacity(CHUNK));
        for c in pcm.samples.chunks(CHUNK * 2) {
            l.clear();
            r.clear();
            for f in c.chunks_exact(2) {
                l.push(f[0]);
                r.push(f[1]);
            }
            out.reserve(mp3lame_encoder::max_required_buffer_size(l.len()));
            enc.encode_to_vec(DualPcm { left: &l[..], right: &r[..] }, &mut out).map_err(me)?;
        }
    } else {
        for c in pcm.samples.chunks(CHUNK) {
            out.reserve(mp3lame_encoder::max_required_buffer_size(c.len()));
            enc.encode_to_vec(MonoPcm(c), &mut out).map_err(me)?;
        }
    }
    out.reserve(7200);
    enc.flush_to_vec::<FlushNoGap>(&mut out).map_err(me)?;
    let mut f = File::create(path).map_err(err)?;
    // The Xing/LAME frame goes first: it holds the length and the encoder delay.
    let mut tag = Vec::new();
    if enc.lame_tag_size() > 0 && enc.lame_tag_encode_to_vec(&mut tag).is_some() {
        let id3 = enc.id3v2_tag_size().min(out.len());
        f.write_all(&out[..id3]).map_err(err)?;
        f.write_all(&tag).map_err(err)?;
        f.write_all(&out[id3..]).map_err(err)?;
    } else {
        f.write_all(&out).map_err(err)?;
    }
    Ok(())
}

/// At most this many conversions at once: each holds a whole track in memory.
static SLOTS: Mutex<usize> = Mutex::new(0);
static FREED: Condvar = Condvar::new();
const MAX_AT_ONCE: usize = 3;

struct Slot;
impl Slot {
    fn take() -> Slot {
        let mut n = SLOTS.lock().unwrap();
        while *n >= MAX_AT_ONCE {
            n = FREED.wait(n).unwrap();
        }
        *n += 1;
        Slot
    }
}
impl Drop for Slot {
    fn drop(&mut self) {
        *SLOTS.lock().unwrap() -= 1;
        FREED.notify_one();
    }
}

/// Converts `src` into `dst` (written next to it first, then moved into place).
/// Tags are not carried; write them afterwards.
pub fn convert(src: &Path, dst: &Path, target: Target, opts: &Options) -> Result<(), String> {
    let _slot = Slot::take();
    let pcm = decode(src)?;
    let src_bits = pcm.bits;
    let src_rate = pcm.rate;
    let pcm = resample(pcm, target.sample_rate)?;
    if let Some(dir) = dst.parent() {
        std::fs::create_dir_all(dir).map_err(err)?;
    }
    let tmp = dst.with_extension(format!("{}.deckprep-tmp", target.extension()));
    let result = match target.format {
        Format::Mp3 => encode_mp3(&tmp, &pcm, opts.mp3),
        f => {
            let dither = target.bit_depth < src_bits || src_rate != target.sample_rate;
            let ints = quantize(&pcm.samples, target.bit_depth, dither && target.bit_depth <= 16);
            match f {
                Format::Flac => encode_flac(&tmp, &pcm, &ints, target.bit_depth),
                Format::Wav => encode_wav(&tmp, &pcm, &ints, target.bit_depth),
                _ => encode_aiff(&tmp, &pcm, &ints, target.bit_depth),
            }
        }
    };
    if let Err(e) = result {
        let _ = std::fs::remove_file(&tmp);
        return Err(format!("Conversion failed: {e}"));
    }
    std::fs::rename(&tmp, dst).map_err(|e| format!("Conversion failed: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn info(format: &str, lossless: bool, bits: u16, rate: u32) -> AudioInfo {
        AudioInfo { format: format.into(), lossless, bit_depth: bits, sample_rate: rate, ..Default::default() }
    }

    #[test]
    fn plans() {
        let flac16 = Options { format: Format::Flac, bit_depth: Some(16), sample_rate: Some(44100), ..Default::default() };
        assert_eq!(plan(&info("wav", true, 24, 48000), &flac16), Some(Target { format: Format::Flac, bit_depth: 16, sample_rate: 44100 }));
        assert_eq!(plan(&info("flac", true, 16, 44100), &flac16), None);
        assert_eq!(plan(&info("mp3", false, 16, 44100), &flac16), None, "lossy stays unless asked");
        let lossy = Options { convert_lossy: true, ..flac16 };
        assert!(plan(&info("aac", false, 16, 44100), &lossy).is_some());
        let mp3 = Options { format: Format::Mp3, convert_lossy: true, ..Default::default() };
        assert_eq!(plan(&info("mp3", false, 16, 44100), &mp3), None);
        assert_eq!(plan(&info("wav", true, 24, 96000), &mp3).unwrap().sample_rate, 48000);
        let keep = Options { sample_rate: Some(48000), ..Default::default() };
        assert_eq!(plan(&info("aiff", true, 24, 96000), &keep).unwrap().format, Format::Aiff);
        assert_eq!(plan(&info("aiff", true, 24, 96000), &Options::default()), None);
    }

    #[test]
    fn round_trip() {
        let dir = std::env::temp_dir().join(format!("deckprep-conv-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let rate = 44100;
        let samples: Vec<f32> = (0..rate * 3).flat_map(|i| {
            let v = (i as f32 * 440.0 * std::f32::consts::TAU / rate as f32).sin() * 0.5;
            [v, v]
        }).collect();
        let pcm = Pcm { channels: 2, rate: rate as u32, bits: 24, samples };
        let ints = quantize(&pcm.samples, 16, true);
        for (name, f) in [("t.flac", Format::Flac), ("t.wav", Format::Wav), ("t.aiff", Format::Aiff)] {
            let p = dir.join(name);
            match f {
                Format::Flac => encode_flac(&p, &pcm, &ints, 16).unwrap(),
                Format::Wav => encode_wav(&p, &pcm, &ints, 16).unwrap(),
                _ => encode_aiff(&p, &pcm, &ints, 16).unwrap(),
            }
            let back = decode(&p).unwrap_or_else(|e| panic!("{name}: {e} {}", p.display()));
            assert_eq!(back.frames(), pcm.frames(), "{name}");
            let tags = crate::model::Tags { title: "T".into(), artist: "A".into(), ..Default::default() };
            crate::tags::write(&p, &tags, None, crate::keys::Notation::Camelot).unwrap();
            let back = decode(&p).unwrap_or_else(|e| panic!("{name} after tags: {e}"));
            assert_eq!(back.frames(), pcm.frames(), "{name} after tags");
        }
        let p = dir.join("t.mp3");
        encode_mp3(&p, &pcm, Mp3Quality::V0).unwrap();
        assert!(decode(&p).unwrap().frames() >= pcm.frames());
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn extended_rate() {
        assert_eq!(extended(44100), [0x40, 0x0E, 0xAC, 0x44, 0, 0, 0, 0, 0, 0]);
        assert_eq!(extended(48000), [0x40, 0x0E, 0xBB, 0x80, 0, 0, 0, 0, 0, 0]);
    }
}
