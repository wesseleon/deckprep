//! Small generated audio fixtures for tests.

use std::path::{Path, PathBuf};

/// A fresh, empty folder for one test.
pub fn dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("deckprep-test-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// A 16-bit stereo WAV of a 440 Hz tone with a click every half second.
pub fn wav(path: &Path, secs: f32, rate: u32) {
    let spec = hound::WavSpec { channels: 2, sample_rate: rate, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
    let mut w = hound::WavWriter::create(path, spec).unwrap();
    let n = (secs * rate as f32) as usize;
    for i in 0..n {
        let t = i as f32 / rate as f32;
        let click = if (t * 2.0).fract() < 0.01 { 0.5 } else { 0.0 };
        let v = (((t * 440.0 * std::f32::consts::TAU).sin() * 0.3 + click) * 32000.0) as i16;
        w.write_sample(v).unwrap();
        w.write_sample(v).unwrap();
    }
    w.finalize().unwrap();
}

/// A 2-second MP3 with no tags, as bytes.
pub fn mp3_bytes(dir: &Path) -> Vec<u8> {
    let src = dir.join("fixture-src.wav");
    wav(&src, 2.0, 44100);
    let dst = dir.join("fixture.mp3");
    let target = crate::convert::Target { format: crate::convert::Format::Mp3, bit_depth: 16, sample_rate: 44100 };
    crate::convert::convert(&src, &dst, target, &Default::default()).unwrap();
    let bytes = std::fs::read(&dst).unwrap();
    let _ = std::fs::remove_file(&src);
    let _ = std::fs::remove_file(&dst);
    bytes
}
