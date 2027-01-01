//! Quality checks on the decoded audio: peak level, where the highs stop
//! (a lossless file that stops at 16 kHz was made from an MP3), clipping,
//! mono or a silent channel, and long silence at either end.
//!
//! Runs on the full-rate samples the analysis decodes anyway, so it costs no
//! extra decode.

use serde::{Deserialize, Serialize};

/// One thing worth a look, with a plain sentence for the interface.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Issue {
    /// "fakeLossless", "lowSource", "clipping", "mono", "silentChannel", "leadingSilence", "trailingSilence", "heAac".
    pub kind: String,
    pub text: String,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Quality {
    /// Highest sample level in dBFS.
    pub peak_db: f64,
    /// Where the highs stop, when they stop sharply (an encoder's low-pass).
    pub cutoff_hz: Option<f64>,
    pub issues: Vec<Issue>,
}

const FFT: usize = 8192;
/// Below this a sample counts as silence: -60 dBFS.
const SILENT: f32 = 0.001;
/// A run this long at full scale is clipping (single full-scale samples are normal in loud masters).
const CLIP_RUN: usize = 4;
const CLIP_RUNS_TO_FLAG: usize = 30;

fn issue(kind: &str, text: String) -> Issue {
    Issue { kind: kind.into(), text }
}

/// Checks stereo samples at `rate`. `lossless` says what the file claims to be.
pub fn check(left: &[f32], right: &[f32], rate: f64, lossless: bool) -> Quality {
    let mut q = Quality::default();
    if left.is_empty() {
        return q;
    }
    let peak = left.iter().chain(right).fold(0f32, |m, x| m.max(x.abs()));
    q.peak_db = if peak > 0.0 { 20.0 * (peak as f64).log10() } else { -120.0 };

    // Clipping: runs of full-scale samples in either channel.
    let runs = clip_runs(left) + clip_runs(right);
    if runs >= CLIP_RUNS_TO_FLAG {
        q.issues.push(issue("clipping", format!("Clipped in {runs} places: the audio hits full scale and flattens, which sounds harsh on a club system.")));
    }

    // Mono, or one channel silent.
    let (mut sum, mut diff, mut el, mut er) = (0f64, 0f64, 0f64, 0f64);
    for (l, r) in left.iter().zip(right) {
        let (l, r) = (*l as f64, *r as f64);
        sum += (l + r) * (l + r);
        diff += (l - r) * (l - r);
        el += l * l;
        er += r * r;
    }
    let n = left.len() as f64;
    let (rl, rr) = ((el / n).sqrt(), (er / n).sqrt());
    if (rl < 1e-4) != (rr < 1e-4) && rl.max(rr) > 1e-2 {
        let side = if rl < 1e-4 { "left" } else { "right" };
        q.issues.push(issue("silentChannel", format!("The {side} channel is silent: half the sound system will be quiet.")));
    } else if sum > 0.0 && diff / sum < 1e-6 {
        q.issues.push(issue("mono", "Mono: both channels are the same. Fine for old recordings, odd for new ones.".into()));
    }

    // Silence at either end.
    let loud = |i: &usize| left[*i].abs() > SILENT || right[*i].abs() > SILENT;
    if let Some(first) = (0..left.len()).find(loud) {
        let last = (0..left.len()).rev().find(loud).unwrap_or(first);
        let lead = first as f64 / rate;
        let tail = (left.len() - 1 - last) as f64 / rate;
        if lead > 4.0 {
            q.issues.push(issue("leadingSilence", format!("{:.0} seconds of silence before the music starts.", lead)));
        }
        if tail > 10.0 {
            q.issues.push(issue("trailingSilence", format!("{:.0} seconds of silence after the music ends.", tail)));
        }
    }

    // Where the highs stop.
    if rate >= 44_000.0 {
        q.cutoff_hz = cutoff(left, right, rate);
        if let Some(c) = q.cutoff_hz {
            let khz = c / 1000.0;
            if lossless && c < 19_500.0 {
                q.issues.push(issue("fakeLossless", format!("Not really lossless: the highs stop at {khz:.1} kHz, as in an MP3. This file was probably made from one.")));
            } else if !lossless && c < 16_500.0 {
                q.issues.push(issue("lowSource", format!("The highs stop at {khz:.1} kHz: a low-bitrate source, whatever the file's bitrate says.")));
            }
        }
    }
    q
}

fn clip_runs(x: &[f32]) -> usize {
    let (mut runs, mut len) = (0, 0);
    for v in x {
        if v.abs() >= 0.999 {
            len += 1;
            if len == CLIP_RUN {
                runs += 1;
            }
        } else {
            len = 0;
        }
    }
    runs
}

/// The frequency where the spectrum drops off a cliff, if it does. Averages
/// up to 48 windows through the middle of the track, in bands of about 340 Hz.
fn cutoff(left: &[f32], right: &[f32], rate: f64) -> Option<f64> {
    let n = left.len();
    if n < FFT * 4 {
        return None;
    }
    let mut planner = rustfft::FftPlanner::<f32>::new();
    let fft = planner.plan_fft_forward(FFT);
    let window: Vec<f32> = (0..FFT).map(|i| 0.5 - 0.5 * (2.0 * std::f32::consts::PI * i as f32 / FFT as f32).cos()).collect();
    let mut power = vec![0f64; FFT / 2];
    let mut frames = 0;
    let (from, to) = (n / 10, n - n / 10 - FFT);
    let count = 48;
    let mut buf = vec![rustfft::num_complex::Complex32::new(0.0, 0.0); FFT];
    for k in 0..count {
        let start = from + (to - from) * k / count;
        let mut energy = 0f32;
        for i in 0..FFT {
            let s = (left[start + i] + right[start + i]) * 0.5;
            energy += s * s;
            buf[i] = rustfft::num_complex::Complex32::new(s * window[i], 0.0);
        }
        if (energy / FFT as f32).sqrt() < 1e-3 {
            continue; // a quiet passage tells nothing about the highs
        }
        fft.process(&mut buf);
        for (p, c) in power.iter_mut().zip(&buf) {
            *p += c.norm_sqr() as f64;
        }
        frames += 1;
    }
    if frames < 4 {
        return None;
    }
    const BAND: usize = 64;
    let hz_per_bin = rate / FFT as f64;
    let bands: Vec<f64> = power.chunks(BAND).map(|c| 10.0 * (c.iter().sum::<f64>() / c.len() as f64 / frames as f64 + 1e-30).log10()).collect();
    let band_hz = |b: usize| (b * BAND) as f64 * hz_per_bin;
    // Reference: the loudest band between 200 Hz and 8 kHz.
    let reference = bands.iter().enumerate().filter(|(b, _)| band_hz(*b) >= 200.0 && band_hz(*b) <= 8_000.0).map(|(_, v)| *v).fold(f64::MIN, f64::max);
    let floor = reference - 70.0;
    // The highest band still above the floor.
    let top = bands.iter().rposition(|v| *v > floor)?;
    // A cliff: three bands (about 1 kHz) higher, at least 25 dB down.
    let above = bands.get(top + 3).copied().unwrap_or(floor - 30.0);
    let at = band_hz(top + 1);
    (bands[top] - above >= 25.0 && at < rate / 2.0 - 1_000.0).then_some(at)
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: f64 = 44_100.0;

    /// Many sines spread up to `top` Hz with random phases: a stand-in for music whose
    /// highs stop at `top` (an MP3's low-pass), or full band at 21 kHz.
    fn noise(secs: f64, lowpass: Option<f64>) -> Vec<f32> {
        let top = lowpass.unwrap_or(21_000.0);
        let n = (secs * RATE) as usize;
        let mut seed = 0x1234_5678u32;
        let mut rnd = || {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            seed as f64 / u32::MAX as f64
        };
        let tones: Vec<(f64, f64)> = (0..300).map(|_| (60.0 + rnd() * (top - 60.0), rnd() * std::f64::consts::TAU)).collect();
        // Leave the step through the samples coarse per tone: phase accumulators keep it cheap.
        let mut x = vec![0f32; n];
        for (hz, phase) in tones {
            let w = std::f64::consts::TAU * hz / RATE;
            let (mut c, mut s) = (phase.cos(), phase.sin());
            let (cw, sw) = (w.cos(), w.sin());
            for v in x.iter_mut() {
                *v += (s * 0.004) as f32;
                let nc = c * cw - s * sw;
                s = s * cw + c * sw;
                c = nc;
            }
        }
        x
    }

    #[test]
    fn full_band_lossless_passes() {
        let x = noise(20.0, None);
        let q = check(&x, &x.iter().map(|v| v * 0.9).collect::<Vec<_>>(), RATE, true);
        assert!(q.issues.is_empty(), "{:?}", q.issues);
    }

    #[test]
    fn lossless_cut_at_16k_is_fake() {
        let x = noise(20.0, Some(16_000.0));
        let y: Vec<f32> = x.iter().map(|v| v * 0.8).collect();
        let q = check(&x, &y, RATE, true);
        let c = q.cutoff_hz.expect("a cutoff");
        assert!((15_500.0..16_600.0).contains(&c), "{c}");
        assert!(q.issues.iter().any(|i| i.kind == "fakeLossless"));
    }

    #[test]
    fn clipping_and_mono_are_found() {
        let x: Vec<f32> = (0..(RATE as usize * 10)).map(|i| ((i as f32 * 0.05).sin() * 1.6).clamp(-1.0, 1.0)).collect();
        let q = check(&x, &x, RATE, false);
        let kinds: Vec<&str> = q.issues.iter().map(|i| i.kind.as_str()).collect();
        assert!(kinds.contains(&"clipping"), "{kinds:?}");
        assert!(kinds.contains(&"mono"), "{kinds:?}");
        assert!(q.peak_db > -0.01);
    }

    #[test]
    fn long_silences_are_found() {
        let mut x = vec![0f32; (RATE * 6.0) as usize];
        x.extend(noise(10.0, None));
        x.extend(vec![0f32; (RATE * 12.0) as usize]);
        let y = x.clone();
        let q = check(&x, &y.iter().map(|v| v * 0.7).collect::<Vec<_>>(), RATE, true);
        let kinds: Vec<&str> = q.issues.iter().map(|i| i.kind.as_str()).collect();
        assert!(kinds.contains(&"leadingSilence") && kinds.contains(&"trailingSilence"), "{kinds:?}");
    }
}
