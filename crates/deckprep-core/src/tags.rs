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

/// Opens a file by its content rather than its extension.
fn open(path: &Path) -> Result<lofty::file::TaggedFile, String> {
    lofty::probe::Probe::open(path)
        .map_err(|e| e.to_string())?
        .guess_file_type()
        .map_err(|e| e.to_string())?
        .read()
        .map_err(|e| e.to_string())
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
        // ID3 can sit in front of FLAC too.
        let size = h.get(6..10).map(|b| b.iter().fold(0usize, |a, x| (a << 7) | (*x as usize & 0x7f))).unwrap_or(0) + 10;
        if h.get(size..size + 4) == Some(b"fLaC") {
            return Some("flac");
        }
        return Some("mp3");
    }
    if h.len() >= 2 && h[0] == 0xFF && h[1] & 0xE0 == 0xE0 {
        return Some(if h[1] & 0x06 == 0 { "m4a" } else { "mp3" }); // ADTS AAC has layer bits 00
    }
    None
}

pub fn read(path: &Path) -> Result<ReadResult, String> {
    let file = open(path)?;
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
pub fn write(path: &Path, tags: &Tags, cover_jpeg: Option<&[u8]>, notation: crate::keys::Notation) -> Result<(), String> {
    let mut file = open(path)?;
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
    file.save_to_path(path, WriteOptions::default()).map_err(|e| e.to_string())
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
    let parts: Vec<&str> = cleaned.split(" - ").map(str::trim).filter(|p| !p.is_empty()).collect();
    match parts.as_slice() {
        [artist, title, ..] => (artist.to_string(), title.to_string()),
        [title] => (String::new(), title.to_string()),
        [] => (String::new(), stem),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_names() {
        assert_eq!(parse_file_name("01 - Daft Punk - One More Time.mp3"), ("Daft Punk".into(), "One More Time".into()));
        assert_eq!(parse_file_name("Finally - CeCe Peniston.mp3"), ("Finally".into(), "CeCe Peniston".into()));
        assert_eq!(parse_file_name(" 39 Times (Confrontation) - Extended Mix.mp3"), ("39 Times (Confrontation)".into(), "Extended Mix".into()));
        assert_eq!(parse_file_name("Solo.flac"), ("".into(), "Solo".into()));
    }
}
