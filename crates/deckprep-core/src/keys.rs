//! Musical keys: Camelot inside the app, and the spellings tags and
//! rekordbox use.

/// (Camelot, rekordbox's musical name) for every key, 1A..12B.
const WHEEL: [(&str, &str); 24] = [
    ("1A", "Abm"), ("1B", "B"),
    ("2A", "Ebm"), ("2B", "F#"),
    ("3A", "Bbm"), ("3B", "Db"),
    ("4A", "Fm"), ("4B", "Ab"),
    ("5A", "Cm"), ("5B", "Eb"),
    ("6A", "Gm"), ("6B", "Bb"),
    ("7A", "Dm"), ("7B", "F"),
    ("8A", "Am"), ("8B", "C"),
    ("9A", "Em"), ("9B", "G"),
    ("10A", "Bm"), ("10B", "D"),
    ("11A", "F#m"), ("11B", "A"),
    ("12A", "Dbm"), ("12B", "E"),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum Notation {
    #[default]
    Camelot,
    Musical,
}

/// Any common key spelling to Camelot: "8A", "08A", "Am", "A minor",
/// "a min", "G#m", "Abm", "1m" (Open Key), "C major". None if unknown.
pub fn to_camelot(s: &str) -> Option<String> {
    let t = s.trim();
    if t.is_empty() {
        return None;
    }
    let lower = t.to_ascii_lowercase();
    // Camelot: 1-12 then A/B.
    if let Some(c) = lower.strip_suffix('a').or_else(|| lower.strip_suffix('b')) {
        if let Ok(n) = c.trim().parse::<u32>() {
            if (1..=12).contains(&n) {
                let letter = if lower.ends_with('a') { 'A' } else { 'B' };
                return Some(format!("{n}{letter}"));
            }
        }
    }
    // Open Key: 1-12 then m/d.
    if let Some(c) = lower.strip_suffix('m').or_else(|| lower.strip_suffix('d')) {
        if let Ok(n) = c.trim().parse::<u32>() {
            if (1..=12).contains(&n) {
                let letter = if lower.ends_with('m') { 'A' } else { 'B' };
                return Some(format!("{}{letter}", (n + 6) % 12 + 1));
            }
        }
    }
    // Musical: a note, an accidental, then minor/major in some spelling.
    let mut chars = t.chars();
    let note = chars.next()?.to_ascii_uppercase();
    let base = match note {
        'C' => 0,
        'D' => 2,
        'E' => 4,
        'F' => 5,
        'G' => 7,
        'A' => 9,
        'B' => 11,
        _ => return None,
    };
    let rest: String = chars.collect();
    let (shift, rest) = if let Some(r) = rest.strip_prefix('#').or_else(|| rest.strip_prefix('♯')) {
        (1, r)
    } else if let Some(r) = rest.strip_prefix('b').or_else(|| rest.strip_prefix('♭')) {
        (-1, r)
    } else {
        (0, rest.as_str())
    };
    let r = rest.trim().to_ascii_lowercase();
    let minor = match r.as_str() {
        "" | "maj" | "major" | "dur" => false,
        "m" | "min" | "minor" | "moll" => true,
        _ => return None,
    };
    let pitch = (base + shift + 12) % 12;
    Some(camelot_of(pitch, minor).to_string())
}

/// Camelot for a pitch class (0 = C) and mode.
pub fn camelot_of(pitch: i32, minor: bool) -> &'static str {
    // C major is 8B; each fifth up is one step on the wheel.
    // A minor key shares its number with its relative major, 3 semitones up.
    let major_pitch = if minor { pitch + 3 } else { pitch };
    let fifths = (major_pitch * 7).rem_euclid(12); // steps round the circle of fifths from C
    let n = ((fifths + 7) % 12 + 1) as usize;
    WHEEL[(n - 1) * 2 + usize::from(!minor)].0
}

/// The name to show or write in the chosen notation.
pub fn display(camelot: &str, notation: Notation) -> String {
    match notation {
        Notation::Camelot => camelot.to_string(),
        Notation::Musical => WHEEL.iter().find(|(c, _)| *c == camelot).map(|(_, m)| m.to_string()).unwrap_or_else(|| camelot.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spellings() {
        assert_eq!(to_camelot("Am").as_deref(), Some("8A"));
        assert_eq!(to_camelot("A minor").as_deref(), Some("8A"));
        assert_eq!(to_camelot("08A").as_deref(), Some("8A"));
        assert_eq!(to_camelot("C").as_deref(), Some("8B"));
        assert_eq!(to_camelot("G#m").as_deref(), Some("1A"));
        assert_eq!(to_camelot("Abm").as_deref(), Some("1A"));
        assert_eq!(to_camelot("F#").as_deref(), Some("2B"));
        assert_eq!(to_camelot("Db").as_deref(), Some("3B"));
        assert_eq!(to_camelot("1m").as_deref(), Some("8A"));
        assert_eq!(to_camelot("12b").as_deref(), Some("12B"));
        assert_eq!(to_camelot("E").as_deref(), Some("12B"));
        assert_eq!(to_camelot("nonsense"), None);
    }

    #[test]
    fn wheel_is_consistent() {
        for (c, m) in WHEEL {
            assert_eq!(to_camelot(m).as_deref(), Some(c), "{m}");
            assert_eq!(display(c, Notation::Musical), m);
        }
    }
}
