//! Suggested hot cues: the places a DJ usually marks, found from the beat grid and
//! the loudness of each phrase. Intro, each drop, each breakdown and the outro, on
//! the first beat of their bar, as the hot cues A–H.

use crate::model::CuePoint;
use cdj_export::anlz::Beat;

/// Bars in a phrase: dance music changes section every 8 bars (often 16 or 32).
const PHRASE_BARS: usize = 8;

/// `beats`: the grid (position in bar and time). `detail`: the scrolling waveform,
/// 150 columns a second, height in the low 5 bits.
pub fn suggest(beats: &[Beat], detail: &[u8]) -> Vec<CuePoint> {
    let downbeats: Vec<u32> = beats.iter().filter(|b| b.number == 1).map(|b| b.ms).collect();
    if downbeats.len() < PHRASE_BARS * 2 || detail.is_empty() {
        return vec![];
    }
    let height = |ms: u32| detail.get((ms as u64 * 150 / 1000) as usize).map(|b| (b & 0x1F) as f64);
    // Loudness of each phrase: the mean height over its bars.
    let phrases: Vec<(u32, f64)> = downbeats
        .chunks(PHRASE_BARS)
        .filter(|c| c.len() == PHRASE_BARS)
        .enumerate()
        .map(|(i, c)| {
            let start = c[0];
            let end = downbeats.get((i + 1) * PHRASE_BARS).copied().unwrap_or(c[PHRASE_BARS - 1] + (c[1] - c[0]));
            let (mut sum, mut n) = (0.0, 0.0);
            let mut ms = start;
            while ms < end {
                if let Some(h) = height(ms) {
                    sum += h;
                    n += 1.0;
                }
                ms += 1000 / 150 + 1;
            }
            (start, if n > 0.0 { sum / n } else { 0.0 })
        })
        .collect();
    if phrases.len() < 2 {
        return vec![];
    }
    // Loud is nearer the loudest phrases than the quietest.
    let mut sorted: Vec<f64> = phrases.iter().map(|p| p.1).collect();
    sorted.sort_by(|a, b| a.total_cmp(b));
    let lo = sorted[sorted.len() / 5];
    let hi = sorted[sorted.len() * 4 / 5];
    if hi - lo < 1.5 {
        // One level all the way through: only the start is worth marking.
        return vec![cue(1, phrases[0].0, "Intro")];
    }
    let loud: Vec<bool> = phrases.iter().map(|p| p.1 >= (lo + hi) / 2.0).collect();
    let last_loud = loud.iter().rposition(|l| *l).unwrap_or(0);

    let mut marks: Vec<(u32, String)> = vec![(phrases[0].0, "Intro".into())];
    let mut drops = 0;
    for i in 1..phrases.len() {
        if loud[i] && !loud[i - 1] {
            drops += 1;
            marks.push((phrases[i].0, if drops == 1 { "Drop".into() } else { format!("Drop {drops}") }));
        } else if !loud[i] && loud[i - 1] {
            marks.push((phrases[i].0, if i > last_loud { "Outro".into() } else { "Breakdown".into() }));
        }
    }
    // A track that starts loud: its first drop is at the start.
    if loud[0] {
        marks[0].1 = "Intro (Drop)".into();
    }
    marks.truncate(8);
    marks.into_iter().enumerate().map(|(i, (ms, label))| cue(i as u32 + 1, ms, &label)).collect()
}

fn cue(slot: u32, ms: u32, label: &str) -> CuePoint {
    CuePoint { slot, ms, loop_end_ms: None, comment: label.into(), color: 0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_intro_drop_breakdown_and_outro() {
        // 128 BPM: a bar is 1875 ms. 64 bars: 16 quiet, 16 loud, 8 quiet, 16 loud, 8 quiet.
        let beats = cdj_export::anlz::grid(128.0, 0.0, 64.0 * 1.875);
        let level = |bar: usize| match bar {
            0..=15 => 6u8,
            16..=31 => 28,
            32..=39 => 8,
            40..=55 => 28,
            _ => 5,
        };
        let detail: Vec<u8> = (0..(64.0 * 1.875 * 150.0) as usize).map(|i| level((i as f64 / 150.0 / 1.875) as usize)).collect();
        let cues = suggest(&beats, &detail);
        let labels: Vec<&str> = cues.iter().map(|c| c.comment.as_str()).collect();
        assert_eq!(labels, ["Intro", "Drop", "Breakdown", "Drop 2", "Outro"]);
        let bar = |c: &CuePoint| (c.ms as f64 / 1875.0).round() as u32;
        assert_eq!(cues.iter().map(bar).collect::<Vec<_>>(), [0, 16, 32, 40, 56]);
        assert_eq!(cues.iter().map(|c| c.slot).collect::<Vec<_>>(), [1, 2, 3, 4, 5]);
    }

    #[test]
    fn flat_tracks_only_get_an_intro() {
        let beats = cdj_export::anlz::grid(128.0, 0.0, 120.0);
        let cues = suggest(&beats, &vec![20u8; 120 * 150]);
        assert_eq!(cues.len(), 1);
    }
}
