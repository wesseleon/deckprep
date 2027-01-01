//! Reading and writing tags and cover art in audio files.

use crate::model::{AudioInfo, Tags};
use lofty::config::WriteOptions;
use lofty::picture::{MimeType, Picture, PictureType};
use lofty::prelude::*;
use lofty::tag::{ItemKey, Tag};
use std::path::Path;

pub struct ReadResult {
    pub tags: Tags,
    pub info: AudioInfo,
    /// The front cover (or first picture), as stored.
    pub picture: Option<Vec<u8>>,
}

fn text(tag: &Tag, key: ItemKey) -> String {
    tag.get_string(key).map(|s| s.trim().trim_matches('\0').to_string()).unwrap_or_default()
}

/// "3", "3/12", "03" → 3.
fn number(s: &str) -> Option<u32> {
    s.split('/').next()?.trim().parse().ok().filter(|n| *n > 0)
}

/// A lofty error with its causes ("failed to parse Mpeg file" alone says
/// nothing about what was wrong).
fn chain(e: &dyn std::error::Error) -> String {
    let mut s = e.to_string();
    let mut src = e.source();
    while let Some(x) = src {
        s.push_str(": ");
        s.push_str(&x.to_string());
        src = x.source();
    }
    s
}

fn open_with(path: &Path, opts: lofty::config::ParseOptions) -> Result<lofty::file::TaggedFile, String> {
    lofty::probe::Probe::open(path)
        .map_err(|e| chain(&e))?
        .options(opts)
        .guess_file_type()
        .map_err(|e| chain(&e))?
        .read()
        .map_err(|e| chain(&e))
}

/// How a file was opened.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Opened {
    /// Tags read as they are.
    Whole,
    /// A damaged tag was read around its broken frames.
    Relaxed,
    /// The tag couldn't be read at all; the file opened without it.
    WithoutTags,
}

/// Opens a file by its content rather than its extension. A tag lofty can't
/// parse (bad text encodings, ID3v2.4 frames with plain instead of syncsafe
/// sizes, as some taggers write) is read leniently, and failing that, skipped.
fn open(path: &Path) -> Result<(lofty::file::TaggedFile, Opened), String> {
    use lofty::config::{ParseOptions, ParsingMode};
    let first = match open_with(path, ParseOptions::new()) {
        Ok(f) => return Ok((f, Opened::Whole)),
        Err(e) => e,
    };
    if let Ok(f) = open_with(path, ParseOptions::new().parsing_mode(ParsingMode::Relaxed)) {
        return Ok((f, Opened::Relaxed));
    }
    match open_with(path, ParseOptions::new().read_tags(false)) {
        Ok(f) => Ok((f, Opened::WithoutTags)),
        Err(_) => Err(first),
    }
}

/// The extension a file's content calls for: mp3, m4a, flac, wav or aiff.
/// None for content players don't play (or that can't be read).
pub fn sniff(path: &Path) -> Option<&'static str> {
    use std::io::Read;
    let mut head = vec![0u8; 64 * 1024];
    let n = std::fs::File::open(path).ok()?.read(&mut head).ok()?;
    let h = &head[..n];
    if h.starts_with(b"fLaC") {
        return Some("flac");
    }
    if h.len() >= 12 && &h[..4] == b"RIFF" && &h[8..12] == b"WAVE" {
        return Some("wav");
    }
    if h.len() >= 12 && &h[..4] == b"FORM" && (&h[8..12] == b"AIFF" || &h[8..12] == b"AIFC") {
        return Some("aiff");
    }
    if h.len() >= 8 && &h[4..8] == b"ftyp" {
        // AAC or ALAC in MP4; players read both as .m4a.
        let has = |pat: &[u8]| h.windows(pat.len()).any(|w| w == pat);
        if has(b"mp4a") || has(b"alac") || !has(b"moov") {
            return Some("m4a");
        }
        return None;
    }
    if h.starts_with(b"ID3") {
        // ID3 can sit in front of FLAC and raw AAC too.
        let size = h.get(6..10).map(|b| b.iter().fold(0usize, |a, x| (a << 7) | (*x as usize & 0x7f))).unwrap_or(0) + 10;
        if h.get(size..size + 4) == Some(b"fLaC") {
            return Some("flac");
        }
        if let Some(b) = h.get(size..size + 2) {
            if b[0] == 0xFF && b[1] & 0xF6 == 0xF0 {
                return Some("aac");
            }
        }
        return Some("mp3");
    }
    if h.len() >= 2 && h[0] == 0xFF && h[1] & 0xE0 == 0xE0 {
        // ADTS (raw AAC) has layer bits 00. It isn't MP4, so it keeps .aac.
        return Some(if h[1] & 0x06 == 0 { "aac" } else { "mp3" });
    }
    None
}

pub fn read(path: &Path) -> Result<ReadResult, String> {
    let (file, _) = open(path)?;
    let p = file.properties();
    let (format, lossless) = match file.file_type() {
        lofty::file::FileType::Flac => ("flac", true),
        lofty::file::FileType::Wav => ("wav", true),
        lofty::file::FileType::Aiff => ("aiff", true),
        // ALAC reports a bit depth, AAC doesn't.
        lofty::file::FileType::Mp4 if p.bit_depth().is_some() => ("alac", true),
        lofty::file::FileType::Mp4 | lofty::file::FileType::Aac => ("aac", false),
        lofty::file::FileType::Mpeg => ("mp3", false),
        _ => ("", false),
    };
    let info = AudioInfo {
        format: format.into(),
        lossless,
        duration: p.duration().as_secs_f64(),
        bitrate: p.audio_bitrate().unwrap_or(0),
        sample_rate: p.sample_rate().unwrap_or(0),
        bit_depth: p.bit_depth().unwrap_or(16) as u16,
        size: std::fs::metadata(path).map(|m| m.len()).unwrap_or(0),
    };
    let Some(tag) = file.primary_tag().or_else(|| file.first_tag()) else {
        return Ok(ReadResult { tags: Tags::default(), info, picture: None });
    };
    let bpm = [ItemKey::Bpm, ItemKey::IntegerBpm]
        .into_iter()
        .find_map(|k| tag.get_string(k).and_then(|s| s.trim().replace(',', ".").parse::<f64>().ok()))
        .filter(|b| *b > 0.0);
    let year = [ItemKey::Year, ItemKey::RecordingDate, ItemKey::ReleaseDate, ItemKey::OriginalReleaseDate]
        .into_iter()
        .find_map(|k| tag.get_string(k).and_then(|s| s.get(..4)?.parse::<u16>().ok()))
        .filter(|y| *y > 1800);
    let tags = Tags {
        title: text(tag, ItemKey::TrackTitle),
        artist: text(tag, ItemKey::TrackArtist),
        album_artist: text(tag, ItemKey::AlbumArtist),
        album: text(tag, ItemKey::AlbumTitle),
        track_number: tag.get_string(ItemKey::TrackNumber).and_then(number),
        disc_number: tag.get_string(ItemKey::DiscNumber).and_then(number),
        genre: text(tag, ItemKey::Genre),
        year,
        label: {
            let l = text(tag, ItemKey::Label);
            if l.is_empty() { text(tag, ItemKey::Publisher) } else { l }
        },
        remixer: text(tag, ItemKey::Remixer),
        comment: text(tag, ItemKey::Comment),
        isrc: text(tag, ItemKey::Isrc),
        bpm,
        key: crate::keys::to_camelot(&text(tag, ItemKey::InitialKey)).unwrap_or_default(),
    };
    let picture = tag
        .pictures()
        .iter()
        .find(|p| p.pic_type() == PictureType::CoverFront)
        .or_else(|| tag.pictures().first())
        .map(|p| p.data().to_vec());
    Ok(ReadResult { tags, info, picture })
}

fn set(tag: &mut Tag, key: ItemKey, value: &str) {
    if value.trim().is_empty() {
        tag.remove_key(key);
    } else {
        tag.insert_text(key, value.trim().to_string());
    }
}

/// Writes `tags` (and a new front cover, when given) into the file. Fields
/// left empty are removed. Keys go in the chosen notation.
///
/// A tag that can't be read at all is replaced by a new one holding `tags`.
pub fn write(path: &Path, tags: &Tags, cover_jpeg: Option<&[u8]>, notation: crate::keys::Notation) -> Result<(), String> {
    let (mut file, how) = open(path)?;
    if how == Opened::WithoutTags {
        // Only an MP3's tag can be replaced safely: it sits apart from the audio. In other
        // formats a new tag could take the pictures (or other blocks) with it.
        if file.file_type() != lofty::file::FileType::Mpeg {
            return Err("The file's tags are damaged and can't be read".into());
        }
        if strip_id3v2(path)? {
            // The old tag is gone; the new one goes where it was.
            (file, _) = open(path)?;
        }
    }
    let tag_type = file.primary_tag_type();
    if file.tag(tag_type).is_none() {
        file.insert_tag(Tag::new(tag_type));
    }
    let tag = file.tag_mut(tag_type).ok_or("no tag")?;
    set(tag, ItemKey::TrackTitle, &tags.title);
    set(tag, ItemKey::TrackArtist, &tags.artist);
    set(tag, ItemKey::AlbumArtist, &tags.album_artist);
    set(tag, ItemKey::AlbumTitle, &tags.album);
    set(tag, ItemKey::TrackNumber, &tags.track_number.map(|n| n.to_string()).unwrap_or_default());
    set(tag, ItemKey::DiscNumber, &tags.disc_number.map(|n| n.to_string()).unwrap_or_default());
    set(tag, ItemKey::Genre, &tags.genre);
    set(tag, ItemKey::Year, &tags.year.map(|n| n.to_string()).unwrap_or_default());
    set(tag, ItemKey::RecordingDate, &tags.year.map(|n| n.to_string()).unwrap_or_default());
    set(tag, ItemKey::Label, &tags.label);
    set(tag, ItemKey::Remixer, &tags.remixer);
    set(tag, ItemKey::Comment, &tags.comment);
    set(tag, ItemKey::Isrc, &tags.isrc);
    let key = if tags.key.is_empty() { String::new() } else { crate::keys::display(&tags.key, notation) };
    set(tag, ItemKey::InitialKey, &key);
    match tags.bpm {
        Some(b) => {
            // ID3 only takes whole numbers (TBPM); MP4 and Vorbis take decimals too.
            tag.insert_text(ItemKey::IntegerBpm, format!("{}", b.round() as u32));
            tag.insert_text(ItemKey::Bpm, format!("{b:.2}"));
        }
        None => {
            tag.remove_key(ItemKey::IntegerBpm);
            tag.remove_key(ItemKey::Bpm);
        }
    }
    if let Some(jpeg) = cover_jpeg {
        tag.remove_picture_type(PictureType::CoverFront);
        tag.push_picture(Picture::unchecked(jpeg.to_vec()).pic_type(PictureType::CoverFront).mime_type(MimeType::Jpeg).build());
    }
    file.save_to_path(path, WriteOptions::default()).map_err(|e| format!("Couldn't write the tags: {}", chain(&e)))
}

/// Is there an MPEG audio frame header at `h[i..]`?
fn mpeg_frame_at(h: &[u8], i: usize) -> bool {
    h.len() >= i + 4 && h[i] == 0xFF && h[i + 1] & 0xE0 == 0xE0 && h[i + 1] & 0x06 != 0 && h[i + 2] & 0xF0 != 0xF0 && h[i + 2] & 0x0C != 0x0C
}

/// Cuts an ID3v2 tag that can't be read off the front of an MP3, up to its
/// first audio frame (its stated size can be off too). False when the file
/// doesn't start with one.
fn strip_id3v2(path: &Path) -> Result<bool, String> {
    let data = std::fs::read(path).map_err(|e| e.to_string())?;
    if !data.starts_with(b"ID3") || data.len() < 10 {
        return Ok(false);
    }
    let size = data[6..10].iter().fold(0usize, |a, x| (a << 7) | (*x as usize & 0x7f)) + 10;
    let footer = if data[5] & 0x10 != 0 { 10 } else { 0 };
    let stated = (size + footer).min(data.len());
    // Where the audio starts: right after the stated size, else the first
    // frame sync after it.
    let start = (stated..data.len().min(stated + 256 * 1024))
        .find(|&i| mpeg_frame_at(&data, i))
        .ok_or("Couldn't find the audio after the damaged ID3 tag")?;
    let tmp = path.with_extension("deckprep-tmp");
    std::fs::write(&tmp, &data[start..]).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, path).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        e.to_string()
    })?;
    Ok(true)
}

/// Guesses artist, title and mix name from a file name such as
/// "01 - Artist - Title (Extended Mix).mp3" or "Title - Artist.mp3".
pub fn parse_file_name(name: &str) -> (String, String) {
    let stem = Path::new(name).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    let cleaned = stem.replace('_', " ");
    // A track number needs a separator ("01 - ", "3. ") or a leading zero
    // ("01 "), so titles such as "39 Times" keep their number.
    let re_num = regex::Regex::new(r"^\s*(?:\d{1,3}\s*[-.)]|0\d|[A-D]\d\s*[-.)])\s+").unwrap();
    let cleaned = re_num.replace(&cleaned, "").to_string();
    // Placeholders a tagger left unfilled ("%{artist", "{title}", "%artist%", "$artist") aren't names.
    let placeholder = regex::Regex::new(r"^(?:[%$]?\{\s*[A-Za-z]*\s*\}?|%[A-Za-z]+%?|\$[A-Za-z]+)$").unwrap();
    let parts: Vec<&str> = cleaned.split(" - ").map(str::trim).filter(|p| !p.is_empty() && !placeholder.is_match(p)).collect();
    match parts.as_slice() {
        [artist, title, ..] => (artist.to_string(), title.to_string()),
        [title] => (String::new(), title.to_string()),
        [] => (String::new(), stem),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil;

    fn syncsafe(n: usize) -> [u8; 4] {
        [((n >> 21) & 0x7f) as u8, ((n >> 14) & 0x7f) as u8, ((n >> 7) & 0x7f) as u8, (n & 0x7f) as u8]
    }

    /// An ID3v2 tag of `version` holding `frames`, stating `size`.
    fn id3(version: u8, frames: &[u8], size: usize) -> Vec<u8> {
        [b"ID3".to_vec(), vec![version, 0, 0], syncsafe(size).to_vec(), frames.to_vec()].concat()
    }

    /// A frame with a plain (not syncsafe) size, as some taggers write in ID3v2.4.
    fn frame(id: &[u8], body: &[u8]) -> Vec<u8> {
        [id.to_vec(), (body.len() as u32).to_be_bytes().to_vec(), vec![0, 0], body.to_vec()].concat()
    }

    #[test]
    fn damaged_id3_tags_get_replaced() {
        let dir = testutil::dir("tags-damaged");
        let audio = testutil::mp3_bytes(&dir);
        let cases = [
            // v2.4 with a 201-byte frame whose size isn't syncsafe: read as 329 bytes.
            ("nonsyncsafe", id3(4, &frame(b"TIT2", &[b'x'; 201]), 211)),
            // A text frame with an encoding byte that doesn't exist.
            ("encoding", id3(3, &frame(b"TIT2", b"\x09abc"), 14)),
            // A tag whose stated size is a byte off, then the audio.
            ("off_by_one", id3(4, &frame(b"TIT2", &[b'x'; 200]), 211)),
            // A picture frame that claims more than the tag holds.
            ("picture", id3(3, &[b"APIC".to_vec(), 900u32.to_be_bytes().to_vec(), vec![0, 0], b"\x00image/jpeg\x00\x03\x00junk".to_vec()].concat(), 910)),
        ];
        for (name, tag) in cases {
            let p = dir.join(format!("{name}.mp3"));
            std::fs::write(&p, [tag, audio.clone()].concat()).unwrap();
            let before = read(&p).unwrap_or_else(|e| panic!("{name}: read {e}"));
            assert!(before.info.duration > 1.5, "{name}: the audio is still found");
            let t = Tags { title: "New".into(), artist: "Art".into(), ..Default::default() };
            write(&p, &t, None, crate::keys::Notation::Camelot).unwrap_or_else(|e| panic!("{name}: write {e}"));
            let after = read(&p).unwrap();
            assert_eq!((after.tags.title.as_str(), after.tags.artist.as_str()), ("New", "Art"), "{name}");
            assert!((after.info.duration - before.info.duration).abs() < 0.1, "{name}: no audio lost");
            assert!(crate::convert::decode(&p).is_ok(), "{name}: still plays");
        }
    }

    #[test]
    fn errors_say_why() {
        let dir = testutil::dir("tags-why");
        let p = dir.join("not-audio.mp3");
        std::fs::write(&p, vec![0x42u8; 4000]).unwrap();
        let e = read(&p).err().unwrap();
        assert!(e.contains(':'), "the cause is in the message: {e}");
    }

    #[test]
    fn file_names() {
        assert_eq!(parse_file_name("01 - Daft Punk - One More Time.mp3"), ("Daft Punk".into(), "One More Time".into()));
        assert_eq!(parse_file_name("Finally - CeCe Peniston.mp3"), ("Finally".into(), "CeCe Peniston".into()));
        assert_eq!(parse_file_name(" 39 Times (Confrontation) - Extended Mix.mp3"), ("39 Times (Confrontation)".into(), "Extended Mix".into()));
        assert_eq!(parse_file_name("Solo.flac"), ("".into(), "Solo".into()));
        // A name from a pattern with a field left unfilled.
        assert_eq!(parse_file_name("Fender Bender - %{artist.mp3"), ("".into(), "Fender Bender".into()));
        assert_eq!(parse_file_name("{artist} - Groove Me.mp3"), ("".into(), "Groove Me".into()));
    }
}
