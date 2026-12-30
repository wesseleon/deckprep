//! Fuzzy matching of track names and lengths, so a file called
//! "Finally - CeCe Peniston.mp3" finds "CeCe Peniston – Finally (Choice Mix)".

use crate::model::Tags;

/// Words that say nothing about which track it is.
const NOISE: [&str; 8] = ["original mix", "original", "radio edit", "remastered", "remaster", "explicit", "clean", "official"];

/// Lowercase ASCII words, without "feat. …", noise words and punctuation.
pub fn normalize(s: &str) -> String {
    let mut t = deunicode::deunicode(s).to_lowercase();
    for sep in [" feat. ", " feat ", " ft. ", " ft ", " featuring "] {
        if let Some(i) = t.find(sep) {
            // Keep a bracketed remix part after the feature: "x feat y (z remix)".
            let rest = &t[i..];
            let tail = rest.find(['(', '[']).map(|j| rest[j..].to_string()).unwrap_or_default();
            t = format!("{}{}", &t[..i], tail);
        }
    }
    for n in NOISE {
        t = t.replace(n, " ");
    }
    let t: String = t.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { ' ' }).collect();
    t.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// 0–1: how alike two names are, word order aside.
pub fn similarity(a: &str, b: &str) -> f64 {
    let (a, b) = (normalize(a), normalize(b));
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    if a == b {
        return 1.0;
    }
    let sorted = |s: &str| {
        let mut w: Vec<&str> = s.split(' ').collect();
        w.sort_unstable();
        w.join(" ")
    };
    let jw = strsim::jaro_winkler(&a, &b).max(strsim::jaro_winkler(&sorted(&a), &sorted(&b)));
    // One name inside the other ("Finally" in "Finally Choice Mix").
    let contained = if a.contains(&b) || b.contains(&a) {
        let (s, l) = if a.len() < b.len() { (&a, &b) } else { (&b, &a) };
        0.75 + 0.25 * s.len() as f64 / l.len() as f64
    } else {
        0.0
    };
    jw.max(contained)
}

/// Artists, where "A, B & C" and "B feat. A" count as the same people.
pub fn artist_similarity(a: &str, b: &str) -> f64 {
    let split = |s: &str| -> Vec<String> {
        let n = deunicode::deunicode(s).to_lowercase();
        n.split([',', '&', '/', ';', '+'])
            .flat_map(|p| p.split(" x ").map(str::to_string).collect::<Vec<_>>())
            .flat_map(|p| p.split(" and ").map(str::to_string).collect::<Vec<_>>())
            .flat_map(|p| p.split(" feat").map(str::to_string).collect::<Vec<_>>())
            .map(|p| normalize(&p))
            .filter(|p| !p.is_empty())
            .collect()
    };
    let (xa, xb) = (split(a), split(b));
    if xa.is_empty() || xb.is_empty() {
        return 0.0;
    }
    let best: f64 = xa.iter().map(|p| xb.iter().map(|q| similarity(p, q)).fold(0.0, f64::max)).sum::<f64>() / xa.len() as f64;
    best.max(similarity(a, b))
}

/// 0–1 for how close two lengths in seconds are.
pub fn duration_score(a: Option<f64>, b: Option<f64>) -> f64 {
    match (a, b) {
        (Some(a), Some(b)) if a > 0.0 && b > 0.0 => {
            let d = (a - b).abs();
            if d <= 2.0 {
                1.0
            } else if d <= 6.0 {
                0.8
            } else if d <= 15.0 {
                0.4
            } else {
                0.0
            }
        }
        _ => 0.5,
    }
}

/// How well `candidate` describes a local track known as `local` (tags or
/// names guessed from the file) that lasts `duration` seconds.
pub fn score(local: &Tags, duration: Option<f64>, candidate: &Tags, candidate_duration: Option<f64>) -> f64 {
    let title = similarity(&local.title, &candidate.title);
    let artist = if local.artist.is_empty() { 0.5 } else { artist_similarity(&local.artist, &candidate.artist) };
    // The file name order may be "Title - Artist": try it the other way round.
    let swapped = if local.artist.is_empty() {
        0.0
    } else {
        0.55 * similarity(&local.artist, &candidate.title) + 0.45 * artist_similarity(&local.title, &candidate.artist)
    };
    let names = (0.55 * title + 0.45 * artist).max(swapped);
    0.8 * names + 0.2 * duration_score(duration, candidate_duration)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tags(artist: &str, title: &str) -> Tags {
        Tags { artist: artist.into(), title: title.into(), ..Default::default() }
    }

    #[test]
    fn matches_names() {
        assert!(similarity("Finally (Original Mix)", "Finally") > 0.95);
        assert!(artist_similarity("Daft Punk, Romanthony", "Romanthony & Daft Punk") > 0.95);
        assert!(similarity("Night Fever", "Stayin' Alive") < 0.7);
        let s = score(&tags("Finally", "CeCe Peniston"), Some(245.0), &tags("CeCe Peniston", "Finally"), Some(244.0));
        assert!(s > 0.9, "swapped order: {s}");
        let wrong = score(&tags("CeCe Peniston", "Finally"), Some(245.0), &tags("Bee Gees", "Night Fever"), Some(213.0));
        assert!(wrong < 0.6, "{wrong}");
    }
}
