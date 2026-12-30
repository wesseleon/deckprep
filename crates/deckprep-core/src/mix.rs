//! Mix points: where track B comes in, where the bass is swapped and where A
//! leaves, on 8-, 16- and 32-bar phrase boundaries of the beat grid, found from
//! each track's 3-band energy over time.
//!
//! Every time in a [`Transition`] is in seconds of the track it belongs to:
//! `a_*` on A's own timeline, `b_*` on B's.

use serde::{Deserialize, Serialize};

/// How a transition is done.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Style {
    /// A long blend: 32 bars of both tracks, the bass swapped halfway.
    Blend,
    /// 16 bars, B rolling in on its highs and mids, then a bass swap.
    Rolling,
    /// A cut on the phrase: B's drop lands where A's breakdown or outro starts.
    DropSwap,
}

impl Style {
    pub fn bars(self) -> u32 {
        match self {
            Style::Blend => 32,
            Style::Rolling => 16,
            Style::DropSwap => 8,
        }
    }
}

/// One track's shape: its grid and how much is going on, bar by bar.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Profile {
    pub bpm: f64,
    /// First downbeat, seconds.
    pub grid_start: f64,
    pub duration: f64,
    /// Mids and highs per bar, 0..1 (1 = the track's busiest bar).
    pub energy: Vec<f32>,
    /// Bass per bar, 0..1.
    pub bass: Vec<f32>,
}

/// Columns per second of the detail waveform the bands come from.
const COLUMNS_PER_SECOND: f64 = 150.0;

impl Profile {
    pub fn bar_len(&self) -> f64 {
        if self.bpm > 0.0 { 240.0 / self.bpm } else { 0.0 }
    }

    /// Time of the start of bar `n` (0 = the first downbeat).
    pub fn bar_time(&self, n: usize) -> f64 {
        self.grid_start + n as f64 * self.bar_len()
    }

    /// Bar per bar from the 3-band detail (mid, high, low per 1/150 s, as the CDJ-3000 stores it).
    pub fn from_bands(bpm: f64, grid_start: f64, duration: f64, bands: &[u8]) -> Profile {
        let mut p = Profile { bpm, grid_start, duration, ..Default::default() };
        let bar = p.bar_len();
        if bar <= 0.0 || bands.len() < 3 {
            return p;
        }
        let columns = bands.len() / 3;
        let n = (((duration - grid_start).max(0.0)) / bar).floor() as usize;
        for i in 0..n {
            let from = ((p.bar_time(i)) * COLUMNS_PER_SECOND) as usize;
            let to = (((p.bar_time(i + 1)) * COLUMNS_PER_SECOND) as usize).min(columns);
            if from >= to {
                break;
            }
            let (mut e, mut b) = (0f32, 0f32);
            for c in &bands[from * 3..to * 3].chunks_exact(3).collect::<Vec<_>>() {
                e += c[0] as f32 + c[1] as f32;
                b += c[2] as f32;
            }
            let k = (to - from) as f32;
            p.energy.push(e / k);
            p.bass.push(b / k);
        }
        normalise(&mut p.energy);
        normalise(&mut p.bass);
        p
    }

    fn bars(&self) -> usize {
        self.energy.len().min(self.bass.len())
    }

    /// The first bar where the bass comes in hard after a quieter stretch: the drop.
    /// `after` skips the bars before it (for a second drop).
    pub fn drop_bar(&self, after: usize) -> Option<usize> {
        let n = self.bars();
        (after.max(4)..n).step_by(4).find(|&i| {
            let before = mean(&self.bass[i.saturating_sub(8)..i]);
            let now = mean(&self.bass[i..(i + 4).min(n)]);
            now > 0.6 && now > before + 0.25
        })
    }

    /// Where A should start to leave: the start of the last phrase that leaves room for
    /// `bars` bars before the end, preferring one where the track gets quieter (an outro).
    pub fn out_bar(&self, bars: usize) -> usize {
        let n = self.bars();
        if n <= bars {
            return 0;
        }
        let last = n - bars;
        let phrases: Vec<usize> = (0..=last).step_by(8).collect();
        // An outro: from here on, less going on than in the track as a whole.
        let whole = mean(&self.energy);
        phrases
            .iter()
            .rev()
            .take(4)
            .copied()
            .find(|&i| mean(&self.energy[i..n]) < whole * 0.85)
            .or_else(|| phrases.last().copied())
            .unwrap_or(0)
    }

    /// Where B should come in so `bars` bars of intro lead into its drop, on a phrase.
    pub fn in_bar(&self, bars: usize) -> usize {
        match self.drop_bar(0) {
            Some(d) if d >= bars => (d - bars) / 8 * 8,
            _ => 0,
        }
    }
}

fn normalise(v: &mut [f32]) {
    let max = v.iter().cloned().fold(0f32, f32::max);
    if max > 0.0 {
        v.iter_mut().for_each(|x| *x /= max);
    }
}

fn mean(v: &[f32]) -> f32 {
    if v.is_empty() { 0.0 } else { v.iter().sum::<f32>() / v.len() as f32 }
}

/// One move for the DJ, at a time on A's timeline.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Step {
    /// Seconds into A.
    pub at: f64,
    /// What to do, in a few words: "Start B", "Swap the bass".
    pub action: String,
    /// More about it: "From its bar 17, in time with A".
    pub detail: String,
}

/// How to get from A to B.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Transition {
    pub style: Style,
    pub bars: u32,
    /// When B starts, on A's timeline.
    pub a_start: f64,
    /// Where B starts playing from, on B's timeline.
    pub b_start: f64,
    /// When the bass goes from A to B, on A's timeline.
    pub a_bass_swap: f64,
    /// When A is gone, on A's timeline.
    pub a_end: f64,
    /// The same moment on B's timeline: where B is when A has left.
    pub b_end: f64,
    /// Percent to move B's tempo slider so it plays at A's tempo.
    pub pitch: f64,
    /// B played at half or double speed matches better (e.g. 87 into 174).
    pub tempo_ratio: f64,
    /// Both drops together, drum & bass style.
    pub double_drop: bool,
    /// How well the keys sit together, 0 (clash) to 3 (same key).
    pub key_match: u8,
    pub key_note: String,
    pub steps: Vec<Step>,
}

/// How well two Camelot keys mix: 3 same, 2 a neighbour or the relative key, 1 an energy
/// boost (+2) or minor/major of a neighbour, 0 a clash. The note says why.
/// "+2.4%" or "−1.6%", with a real minus sign as the rest of the interface writes it.
fn signed_pct(p: f64) -> String {
    format!("{:+.1}%", p).replacen('-', "\u{2212}", 1)
}

pub fn key_match(a: &str, b: &str) -> (u8, String) {
    let parse = |k: &str| -> Option<(i32, bool)> {
        let minor = k.ends_with('A');
        let n: i32 = k.trim_end_matches(['A', 'B']).parse().ok()?;
        (1..=12).contains(&n).then_some((n, minor))
    };
    let (Some((na, ma)), Some((nb, mb))) = (parse(a), parse(b)) else {
        return (1, "One of the keys is unknown.".into());
    };
    let d = ((nb - na).rem_euclid(12)).min((na - nb).rem_euclid(12));
    let up = (nb - na).rem_euclid(12);
    match (d, ma == mb) {
        (0, true) => (3, "Same key.".into()),
        (0, false) => (2, "Relative key: the same notes, a different mood.".into()),
        (1, true) => (2, "A neighbour on the wheel: mixes cleanly.".into()),
        (2, true) if up == 2 => (1, "Two steps up: an energy boost, keep the blend short.".into()),
        (1, false) => (1, "Diagonal on the wheel: works on a short blend.".into()),
        _ => (0, "The keys clash: cut on the phrase rather than blend.".into()),
    }
}

fn clock(s: f64) -> String {
    let s = s.max(0.0).round() as u64;
    format!("{}:{:02}", s / 60, s % 60)
}

/// The tempo ratio that brings B nearest A: 1, or 2 / 0.5 for half and double time.
fn tempo_ratio(a: f64, b: f64) -> f64 {
    [1.0, 2.0, 0.5].into_iter().min_by(|x, y| ((b * x - a).abs()).total_cmp(&(b * y - a).abs())).unwrap_or(1.0)
}

/// Drum & bass and jungle: mixed drop to drop.
pub fn is_drum_and_bass(bpm: f64) -> bool {
    (160.0..=185.0).contains(&bpm)
}

/// The transition from A into B in a given style. Keys are Camelot ("8A"), empty when unknown.
pub fn plan(a: &Profile, b: &Profile, a_key: &str, b_key: &str, style: Style, double_drop: bool) -> Transition {
    let ratio = tempo_ratio(a.bpm, b.bpm);
    let pitch = if b.bpm > 0.0 { (a.bpm / (b.bpm * ratio) - 1.0) * 100.0 } else { 0.0 };
    let (key_match, key_note) = key_match(a_key, b_key);
    let bars = style.bars() as usize;
    let dnb = is_drum_and_bass(a.bpm) && is_drum_and_bass(b.bpm * ratio);
    // B's bars last as long as A's once it is pitched to A's tempo.
    let bar = a.bar_len();

    let (a_start_bar, b_start_bar, swap_after) = if dnb {
        // Drop to drop: B starts so its first drop lands on A's second (or first) drop.
        let a_drop = a.drop_bar(0).and_then(|d| a.drop_bar(d + 16).or(Some(d))).unwrap_or_else(|| a.out_bar(bars));
        let b_drop = b.drop_bar(0).unwrap_or(bars.min(b.bars()));
        let lead = b_drop.min(32);
        // B's bars in A's bars: at half time one bar of B lasts two of A.
        let lead_a = (lead as f64 * ratio).round() as usize;
        let lead_a = lead_a.min(a_drop);
        (a_drop - lead_a, b_drop - (lead_a as f64 / ratio).round() as usize, lead_a)
    } else {
        match style {
            // On the phrase: B's drop (or its first phrase) lands as A leaves.
            Style::DropSwap => {
                let out = a.out_bar(bars);
                let b_in = b.in_bar(bars);
                (out, b_in, bars / 2)
            }
            Style::Blend | Style::Rolling => {
                let out = a.out_bar(bars);
                (out, b.in_bar(bars), bars / 2)
            }
        }
    };

    let a_start = a.bar_time(a_start_bar);
    let b_start = if b.bpm > 0.0 { b.bar_time(b_start_bar) } else { 0.0 };
    let a_bass_swap = a_start + swap_after as f64 * bar;
    let a_end = (a_start + if dnb && double_drop { (swap_after + 16) as f64 } else { bars.max(swap_after) as f64 } * bar).min(a.duration.max(a_start));
    // B's file runs faster or slower than real time by its pitch.
    let speed = 1.0 + pitch / 100.0;
    let b_end = b_start + (a_end - a_start) * speed;

    let mut steps = vec![];
    if pitch.abs() >= 0.05 || ratio != 1.0 {
        let half = if ratio == 2.0 { " (it runs at half speed against A)" } else if ratio == 0.5 { " (it runs at double speed against A)" } else { "" };
        steps.push(Step {
            at: (a_start - 30.0).max(0.0),
            action: format!("Set B's tempo to {}", signed_pct(pitch)),
            detail: format!("So B plays at {:.1} BPM, as A does{half}. Cue it at {}.", a.bpm, clock(b_start)),
        });
    } else {
        steps.push(Step { at: (a_start - 30.0).max(0.0), action: "Cue B".into(), detail: format!("At {} on B, its bar {}.", clock(b_start), b_start_bar + 1) });
    }
    match (dnb, style) {
        (true, _) => {
            steps.push(Step { at: a_start, action: "Start B".into(), detail: format!("Its drop lands on A's drop {} bars later.", swap_after) });
            if double_drop {
                steps.push(Step { at: a_bass_swap, action: "Double drop".into(), detail: "Both drops play together: cut the bass on one of them.".into() });
                steps.push(Step { at: a_bass_swap + 16.0 * bar, action: "Cut A".into(), detail: "After 16 bars of both, A goes on the next phrase.".into() });
            } else {
                steps.push(Step { at: a_bass_swap, action: "Swap on the drop".into(), detail: "A's bass out, B's in, on the drop.".into() });
                steps.push(Step { at: a_end, action: "A is out".into(), detail: "Fade A's channel down.".into() });
            }
        }
        (false, Style::DropSwap) => {
            steps.push(Step { at: a_start, action: "Start B".into(), detail: format!("{} bars before A's outro, with B's bass cut.", bars) });
            steps.push(Step { at: a_bass_swap, action: "Bring B's highs up".into(), detail: "Let its hats ride over A.".into() });
            steps.push(Step { at: a_end, action: "Swap on the phrase".into(), detail: "Cut A and open B's bass in one move.".into() });
        }
        (false, _) => {
            let rise = if style == Style::Blend { "slowly, over 16 bars" } else { "over 8 bars, highs first" };
            steps.push(Step { at: a_start, action: "Start B".into(), detail: format!("Bass down on B, then its volume up {rise}.") });
            steps.push(Step { at: a_bass_swap, action: "Swap the bass".into(), detail: "Low EQ down on A and up on B, on the downbeat.".into() });
            steps.push(Step { at: a_end, action: "A is out".into(), detail: format!("Fade A's channel down by {}.", clock(a_end)) });
        }
    }
    if key_match == 0 {
        steps.push(Step { at: a_start, action: "Watch the keys".into(), detail: key_note.clone() });
    }
    // In the order they happen; a warning at the same moment comes first.
    steps.sort_by(|x, y| x.at.total_cmp(&y.at).then_with(|| (y.action == "Watch the keys").cmp(&(x.action == "Watch the keys"))));

    Transition { style, bars: bars as u32, a_start, b_start, a_bass_swap, a_end, b_end, pitch, tempo_ratio: ratio, double_drop: dnb && double_drop, key_match, key_note, steps }
}

/// The style that suits a pair: drop swap when the keys clash, a long blend between
/// slow, close tracks, rolling otherwise.
pub fn suggest(a: &Profile, b: &Profile, a_key: &str, b_key: &str) -> Style {
    let (m, _) = key_match(a_key, b_key);
    let gap = (a.bpm - b.bpm * tempo_ratio(a.bpm, b.bpm)).abs();
    if m == 0 || gap > 6.0 {
        Style::DropSwap
    } else if m >= 2 && a.bpm < 128.0 {
        Style::Blend
    } else {
        Style::Rolling
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A track at `bpm`, starting on a downbeat at 0: `intro` bars of hats only, then the
    /// bass in until `outro` bars from the end, then hats only again.
    fn track(bpm: f64, bars: usize, intro: usize, outro: usize) -> Profile {
        let bar = 240.0 / bpm;
        let duration = bars as f64 * bar;
        let columns = (duration * COLUMNS_PER_SECOND) as usize;
        let mut bands = Vec::with_capacity(columns * 3);
        for c in 0..columns {
            let b = ((c as f64 / COLUMNS_PER_SECOND) / bar) as usize;
            let full = b >= intro && b < bars - outro;
            bands.extend([if full { 90 } else { 40 }, 60, if full { 120 } else { 5 }]);
        }
        Profile::from_bands(bpm, 0.0, duration, &bands)
    }

    #[test]
    fn finds_drop_and_outro_on_phrases() {
        let t = track(124.0, 96, 16, 16);
        assert_eq!(t.bars(), 96);
        assert_eq!(t.drop_bar(0), Some(16));
        // 32 bars needed: the last phrase with room starts at bar 64, in the quiet outro's lead.
        let out = t.out_bar(32);
        assert_eq!(out % 8, 0);
        assert!((56..=64).contains(&out), "out at {out}");
        assert_eq!(t.in_bar(16), 0);
    }

    #[test]
    fn blend_swaps_bass_halfway_and_matches_tempo() {
        let a = track(124.0, 96, 16, 16);
        let b = track(122.0, 96, 32, 16);
        let t = plan(&a, &b, "8A", "9A", Style::Blend, false);
        let bar = a.bar_len();
        assert_eq!(t.bars, 32);
        assert!((t.a_bass_swap - t.a_start - 16.0 * bar).abs() < 1e-6);
        assert!((t.a_end - t.a_start - 32.0 * bar).abs() < 1e-6);
        assert!((t.pitch - (124.0 / 122.0 - 1.0) * 100.0).abs() < 1e-6);
        // B comes in on a phrase, 32 bars before its drop at bar 32.
        assert!((t.b_start - b.bar_time(0)).abs() < 1e-6);
        assert_eq!(t.key_match, 2);
        assert!(t.steps.iter().any(|s| s.action == "Swap the bass"));
    }

    #[test]
    fn drum_and_bass_goes_drop_to_drop() {
        let a = track(174.0, 160, 32, 32);
        let b = track(87.0, 80, 16, 16);
        let t = plan(&a, &b, "5A", "5A", Style::Rolling, true);
        assert_eq!(t.tempo_ratio, 2.0);
        assert!(t.double_drop);
        // B's drop lands on A's swap point.
        let a_drop = a.drop_bar(0).unwrap();
        assert!(t.a_bass_swap >= a.bar_time(a_drop) - 1e-6);
        assert!(t.steps.iter().any(|s| s.action == "Double drop"));
    }

    #[test]
    fn keys_score_as_on_the_wheel() {
        assert_eq!(key_match("8A", "8A").0, 3);
        assert_eq!(key_match("8A", "8B").0, 2);
        assert_eq!(key_match("12A", "1A").0, 2);
        assert_eq!(key_match("8A", "10A").0, 1);
        assert_eq!(key_match("8A", "2B").0, 0);
        assert_eq!(suggest(&track(124.0, 64, 8, 8), &track(124.0, 64, 8, 8), "8A", "3B"), Style::DropSwap);
        let t = plan(&track(124.0, 96, 16, 16), &track(124.0, 96, 16, 16), "8A", "3B", Style::DropSwap, false);
        assert!(t.steps.windows(2).all(|w| w[0].at <= w[1].at), "steps out of order");
    }
}
