//! Serato's library: `_Serato_/database V2` (tags), `_Serato_/Subcrates/*.crate` (crates),
//! and the hot cues Serato keeps inside each audio file ("Serato Markers2").
//!
//! The database and crates are runs of fields: a four-letter tag, a big-endian length and
//! the data. Tags starting with "o" hold more fields; "t" and "p" hold UTF-16 text.

use super::{Collection, Entry, List};
use crate::keys;
use crate::model::{CuePoint, Tags};
use base64::Engine;
use std::path::{Path, PathBuf};

fn fields(mut b: &[u8]) -> Vec<([u8; 4], &[u8])> {
    let mut out = vec![];
    while b.len() >= 8 {
        let tag = [b[0], b[1], b[2], b[3]];
        let len = u32::from_be_bytes([b[4], b[5], b[6], b[7]]) as usize;
        let end = (8 + len).min(b.len());
        out.push((tag, &b[8..end]));
        b = &b[end..];
    }
    out
}

fn utf16(b: &[u8]) -> String {
    let units: Vec<u16> = b.chunks_exact(2).map(|c| u16::from_be_bytes([c[0], c[1]])).collect();
    String::from_utf16_lossy(&units).trim_end_matches('\0').trim().to_string()
}

/// "03:45.12" or "225.1" seconds.
fn length(s: &str) -> Option<f64> {
    match s.split_once(':') {
        Some((m, rest)) => Some(m.trim().parse::<f64>().ok()? * 60.0 + rest.trim().parse::<f64>().ok()?),
        None => s.trim().parse().ok(),
    }
}

/// Where Serato's paths start: the drive the `_Serato_` folder is on. Paths are stored
/// without it ("Users/me/Music/a.mp3" for the system disk, "Music/a.mp3" on a stick).
/// The drive a `_Serato_` folder is on: Serato's paths start there.
pub fn volume_root(serato: &Path) -> PathBuf {
    let parent = serato.parent().unwrap_or(Path::new("/"));
    let mut ancestors: Vec<&Path> = parent.ancestors().collect();
    ancestors.reverse();
    // /Volumes/NAME on a Mac, /media/user/NAME or /run/media/user/NAME on Linux.
    for (i, a) in ancestors.iter().enumerate() {
        let n = a.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if n == "Volumes" {
            return ancestors.get(i + 1).map(|p| p.to_path_buf()).unwrap_or_else(|| parent.to_path_buf());
        }
        if n == "media" {
            let depth = if ancestors.get(i + 1).is_some_and(|p| p.read_dir().map(|mut d| d.any(|e| e.is_ok_and(|e| e.path() == parent))).unwrap_or(false)) { 1 } else { 2 };
            return ancestors.get(i + depth).map(|p| p.to_path_buf()).unwrap_or_else(|| parent.to_path_buf());
        }
    }
    ancestors.first().map(|p| p.to_path_buf()).unwrap_or_else(|| PathBuf::from("/"))
}

pub fn parse_database(b: &[u8], root: &Path) -> Vec<Entry> {
    fields(b)
        .into_iter()
        .filter(|(t, _)| t == b"otrk")
        .filter_map(|(_, data)| {
            let mut e = Entry::default();
            let mut tags = Tags::default();
            for (t, v) in fields(data) {
                let s = || utf16(v);
                match &t {
                    b"pfil" => {
                        e.key = s();
                        e.path = Some(root.join(s().trim_start_matches(['/', '\\'])));
                    }
                    b"tsng" => tags.title = s(),
                    b"tart" => tags.artist = s(),
                    b"talb" => tags.album = s(),
                    b"tgen" => tags.genre = s(),
                    b"tlbl" => tags.label = s(),
                    b"tcom" => tags.comment = s(),
                    b"tkey" => tags.key = keys::to_camelot(&s()).unwrap_or_default(),
                    b"tbpm" => tags.bpm = s().parse::<f64>().ok().filter(|b| *b > 0.0).map(|b| (b * 100.0).round() / 100.0),
                    b"ttyr" => tags.year = s().get(..4).and_then(|y| y.parse().ok()).filter(|y: &u16| *y > 0),
                    b"tlen" => e.duration = length(&s()),
                    _ => {}
                }
            }
            e.tags = tags;
            (!e.key.is_empty()).then_some(e)
        })
        .collect()
}

pub fn parse_crate(b: &[u8]) -> Vec<String> {
    fields(b).into_iter().filter(|(t, _)| t == b"otrk").flat_map(|(_, d)| fields(d).into_iter().filter(|(t, _)| t == b"ptrk").map(|(_, v)| utf16(v))).collect()
}

/// Reads a `_Serato_` folder.
pub fn read(dir: &Path) -> Result<Collection, String> {
    let db = std::fs::read(dir.join("database V2")).map_err(|_| format!("No Serato library in {} (database V2 is missing).", dir.display()))?;
    let entries = parse_database(&db, &volume_root(dir));
    let mut lists = vec![];
    if let Ok(files) = std::fs::read_dir(dir.join("Subcrates")) {
        let mut files: Vec<PathBuf> = files.flatten().map(|f| f.path()).filter(|p| p.extension().is_some_and(|e| e == "crate")).collect();
        files.sort();
        for f in files {
            let name = f.file_stem().and_then(|n| n.to_str()).unwrap_or("").replace("%%", " / ");
            if let Ok(b) = std::fs::read(&f) {
                lists.push(List { name, keys: parse_crate(&b) });
            }
        }
    }
    Ok(Collection { app: "serato".into(), entries, lists })
}

fn is_b64(c: u8) -> bool {
    c.is_ascii_alphanumeric() || c == b'+' || c == b'/' || c == b'=' || c == b'\n' || c == b'\r'
}

/// Serato's base64: no padding, line breaks every 72 characters, sometimes a stray last character.
fn b64(text: &[u8]) -> Option<Vec<u8>> {
    let mut clean: Vec<u8> = text.iter().copied().filter(|c| c.is_ascii_alphanumeric() || *c == b'+' || *c == b'/').collect();
    if clean.len() % 4 == 1 {
        clean.pop();
    }
    let engine = base64::engine::GeneralPurpose::new(&base64::alphabet::STANDARD, base64::engine::GeneralPurposeConfig::new().with_decode_padding_mode(base64::engine::DecodePaddingMode::Indifferent).with_decode_allow_trailing_bits(true));
    engine.decode(clean).ok()
}

fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).position(|w| w.eq_ignore_ascii_case(needle))
}

/// The Markers2 payload ("\x01\x01" and base64) after its description, wherever the
/// container put it: an ID3 GEOB frame, a Vorbis comment or an MP4 atom.
fn markers_payload(file: &[u8]) -> Option<Vec<u8>> {
    const DESC: &[u8] = b"Serato Markers2\0";
    let take = |from: &[u8]| -> Vec<u8> { from.iter().copied().take_while(|c| is_b64(*c)).collect() };
    // FLAC and Ogg keep it as a comment, MP4 as an atom: base64 of a GEOB-like block.
    let wrapped = find(file, b"SERATO_MARKERS_V2=").map(|i| take(&file[i + 18..])).or_else(|| {
        let i = find(file, b"markersv2")?;
        let d = find(&file[i..], b"data")? + i;
        Some(take(file.get(d + 12..)?))
    });
    if let Some(w) = wrapped {
        let inner = b64(&w)?;
        let at = find(&inner, DESC)? + DESC.len();
        return Some(inner[at..].to_vec());
    }
    // ID3: a GEOB frame with the description, then "\x01\x01" and the base64.
    let at = find(file, DESC)? + DESC.len();
    Some(file[at..].iter().copied().take_while(|c| is_b64(*c) || *c == 1).collect())
}

/// Hot cues from a file's Serato tags. Loops and the beat grid stay in Serato.
pub fn cues_in_bytes(file: &[u8]) -> Vec<CuePoint> {
    let Some(p) = markers_payload(file) else { return vec![] };
    let body = if p.starts_with(&[1, 1]) { &p[2..] } else { &p[..] };
    let Some(raw) = b64(body) else { return vec![] };
    let mut b = raw.get(2..).unwrap_or(&[]);
    let mut out = vec![];
    while let Some(nul) = b.iter().position(|c| *c == 0) {
        let name = &b[..nul];
        let Some(len) = b.get(nul + 1..nul + 5).map(|l| u32::from_be_bytes([l[0], l[1], l[2], l[3]]) as usize) else { break };
        let Some(data) = b.get(nul + 5..nul + 5 + len) else { break };
        if name == b"CUE" && data.len() >= 12 {
            let index = data[1] as u32;
            let ms = u32::from_be_bytes([data[2], data[3], data[4], data[5]]);
            let label = data[12..].split(|c| *c == 0).next().map(|s| String::from_utf8_lossy(s).into_owned()).unwrap_or_default();
            if index < 8 {
                out.push(CuePoint { slot: index + 1, ms, loop_end_ms: None, comment: label, color: 0 });
            }
        }
        b = &b[nul + 5 + len..];
    }
    out
}

/// How many bytes at the start of the file hold its tags: the ID3 tag's size, or FLAC's
/// metadata blocks. None for formats that keep tags elsewhere.
fn tag_area(head: &[u8]) -> Option<usize> {
    if head.len() >= 10 && &head[..3] == b"ID3" {
        let size = head[6..10].iter().fold(0usize, |n, b| (n << 7) | (*b & 0x7f) as usize);
        return Some(10 + size);
    }
    if head.starts_with(b"fLaC") {
        // Walk the block headers up to the last one; covers are blocks too, so this can be large.
        return Some(usize::MAX);
    }
    None
}

/// Reads the tags at the start of the file (where Serato's markers live) and its hot cues.
pub fn cues_in(path: &Path) -> Vec<CuePoint> {
    use std::io::{Read, Seek, SeekFrom};
    let Ok(mut f) = std::fs::File::open(path) else { return vec![] };
    let mut head = [0u8; 10];
    if f.read_exact(&mut head).is_err() {
        return vec![];
    }
    let _ = f.seek(SeekFrom::Start(0));
    let mut buf = vec![];
    match tag_area(&head) {
        Some(usize::MAX) => {
            // FLAC: the marker, then blocks of a 4-byte header (last flag, type, 24-bit length).
            let mut at = 4u64;
            loop {
                let mut h = [0u8; 4];
                if f.seek(SeekFrom::Start(at)).is_err() || f.read_exact(&mut h).is_err() {
                    break;
                }
                let len = u32::from_be_bytes([0, h[1], h[2], h[3]]) as u64;
                // Type 4 is the Vorbis comment, where Serato keeps its markers.
                if h[0] & 0x7f == 4 {
                    let mut block = vec![0u8; len as usize];
                    if f.read_exact(&mut block).is_ok() {
                        buf.extend(block);
                    }
                }
                at += 4 + len;
                if h[0] & 0x80 != 0 {
                    break;
                }
            }
        }
        Some(n) => {
            let _ = f.take(n as u64).read_to_end(&mut buf);
        }
        // MP4 and the rest: the first 16 MB, which holds the tags in files Serato wrote.
        None => {
            let _ = f.take(16 * 1024 * 1024).read_to_end(&mut buf);
        }
    }
    cues_in_bytes(&buf)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn field(tag: &[u8; 4], data: &[u8]) -> Vec<u8> {
        let mut v = tag.to_vec();
        v.extend((data.len() as u32).to_be_bytes());
        v.extend(data);
        v
    }
    fn text(s: &str) -> Vec<u8> {
        s.encode_utf16().flat_map(|u| u.to_be_bytes()).collect()
    }

    #[test]
    fn reads_the_database_and_a_crate() {
        let mut track = vec![];
        track.extend(field(b"pfil", &text("Music/House/Coastline.flac")));
        track.extend(field(b"tsng", &text("Coastline")));
        track.extend(field(b"tart", &text("Teo Marchetti")));
        track.extend(field(b"tbpm", &text("120.00")));
        track.extend(field(b"tkey", &text("Ebm")));
        track.extend(field(b"tlen", &text("01:52.30")));
        track.extend(field(b"ttyr", &text("2015")));
        let mut db = field(b"vrsn", &text("2.0/Serato Scratch LIVE Database"));
        db.extend(field(b"otrk", &track));
        let e = parse_database(&db, Path::new("/Volumes/DEMO"));
        assert_eq!(e.len(), 1);
        assert_eq!(e[0].path.as_deref(), Some(Path::new("/Volumes/DEMO/Music/House/Coastline.flac")));
        assert_eq!((e[0].tags.title.as_str(), e[0].tags.bpm, e[0].tags.key.as_str(), e[0].tags.year), ("Coastline", Some(120.0), "2A", Some(2015)));
        assert!((e[0].duration.unwrap() - 112.3).abs() < 1e-9);
        let cr = [field(b"vrsn", &text("1.0/Serato ScratchLive Crate")), field(b"otrk", &field(b"ptrk", &text("Music/House/Coastline.flac")))].concat();
        assert_eq!(parse_crate(&cr), vec!["Music/House/Coastline.flac".to_string()]);
        assert_eq!(volume_root(Path::new("/Volumes/DEMO/_Serato_")), Path::new("/Volumes/DEMO"));
        assert_eq!(volume_root(Path::new("/Users/me/Music/_Serato_")), Path::new("/"));
    }

    fn markers() -> Vec<u8> {
        let cue = |i: u8, ms: u32, name: &str| {
            let mut d = vec![0, i];
            d.extend(ms.to_be_bytes());
            d.extend([0, 0xcc, 0, 0, 0, 0]);
            d.extend(name.as_bytes());
            d.push(0);
            let mut e = b"CUE\0".to_vec();
            e.extend((d.len() as u32).to_be_bytes());
            e.extend(d);
            e
        };
        let mut raw = vec![1, 1];
        raw.extend(b"COLOR\0");
        raw.extend(4u32.to_be_bytes());
        raw.extend([0, 0xff, 0xff, 0xff]);
        raw.extend(cue(0, 31_475, "Drop"));
        raw.extend(cue(3, 90_000, ""));
        raw.push(0);
        let text = base64::engine::general_purpose::STANDARD_NO_PAD.encode(raw);
        let mut lines = vec![];
        for chunk in text.as_bytes().chunks(72) {
            lines.extend(chunk);
            lines.push(b'\n');
        }
        let mut p = vec![1, 1];
        p.extend(lines);
        p
    }

    #[test]
    fn reads_hot_cues_from_id3_and_vorbis() {
        // ID3 GEOB: encoding, MIME type, file name, description, then the payload.
        let mut id3 = b"ID3\x04\0\0\0\0\0\0GEOB\0\0\0\0\0\0\0application/octet-stream\0\0Serato Markers2\0".to_vec();
        id3.extend(markers());
        id3.extend([0u8; 16]);
        let c = cues_in_bytes(&id3);
        assert_eq!(c.len(), 2);
        assert_eq!((c[0].slot, c[0].ms, c[0].comment.as_str()), (1, 31_475, "Drop"));
        assert_eq!((c[1].slot, c[1].ms), (4, 90_000));
        // FLAC: a comment holding base64 of the same block, MIME type and description included.
        let mut block = b"application/octet-stream\0\0Serato Markers2\0".to_vec();
        block.extend(markers());
        let mut flac = b"fLaC....SERATO_MARKERS_V2=".to_vec();
        flac.extend(base64::engine::general_purpose::STANDARD.encode(block).as_bytes());
        flac.extend([0u8; 8]);
        assert_eq!(cues_in_bytes(&flac), c);
        assert!(cues_in_bytes(b"no markers here").is_empty());

        // From files: an MP3 whose ID3 size covers the frame, and a FLAC with a cover block first.
        let dir = std::env::temp_dir().join(format!("deckprep-serato-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut mp3 = id3.clone();
        let size = (mp3.len() - 10) as u32;
        mp3[6..10].copy_from_slice(&[(size >> 21 & 0x7f) as u8, (size >> 14 & 0x7f) as u8, (size >> 7 & 0x7f) as u8, (size & 0x7f) as u8]);
        mp3.extend([0xffu8; 4096]);
        std::fs::write(dir.join("a.mp3"), &mp3).unwrap();
        assert_eq!(cues_in(&dir.join("a.mp3")), c);
        let comment = flac[8..].to_vec();
        let mut f = b"fLaC".to_vec();
        f.extend([6, 0, 0, 3, 1, 2, 3]);
        f.push(0x84);
        f.extend(&(comment.len() as u32).to_be_bytes()[1..]);
        f.extend(&comment);
        f.extend([0xffu8; 4096]);
        std::fs::write(dir.join("a.flac"), &f).unwrap();
        assert_eq!(cues_in(&dir.join("a.flac")), c);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
