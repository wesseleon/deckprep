//! A playlist (a gig crate, a set) as other DJ apps read it: a rekordbox XML
//! collection, a Traktor NML collection or a Serato crate. The files point at
//! the tracks where they are now, so the other app finds them.

use std::path::{Path, PathBuf};

use crate::keys::{self, Notation};
use crate::model::TrackItem;

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// "/Users/me/a b.mp3" → "file://localhost/Users/me/a%20b.mp3"; "C:\a b.mp3" → "file://localhost/C:/a%20b.mp3".
fn file_url(path: &str) -> String {
    let p = path.replace('\\', "/");
    let p = if p.starts_with('/') { p } else { format!("/{p}") };
    let mut out = String::from("file://localhost");
    for b in p.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'/' | b'-' | b'_' | b'.' | b'~' | b':' => out.push(b as char),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

fn bpm(t: &TrackItem) -> f64 {
    t.proposed.bpm.or(t.analysis.as_ref().map(|a| a.bpm)).unwrap_or(0.0)
}

/// A rekordbox XML collection holding these tracks and one playlist of them, in order.
/// rekordbox: File → Import → the XML, or set it under Preferences → Advanced → rekordbox xml.
pub fn rekordbox_xml(name: &str, tracks: &[&TrackItem]) -> String {
    let mut x = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<DJ_PLAYLISTS Version=\"1.0.0\">\n  <PRODUCT Name=\"Deckprep\" Version=\"1\" Company=\"Deckprep\"/>\n");
    x += &format!("  <COLLECTION Entries=\"{}\">\n", tracks.len());
    for (i, t) in tracks.iter().enumerate() {
        let p = &t.proposed;
        let stars = if t.favorite { 255 } else { 0 };
        x += &format!(
            "    <TRACK TrackID=\"{}\" Name=\"{}\" Artist=\"{}\" Album=\"{}\" Genre=\"{}\" Label=\"{}\" Year=\"{}\" AverageBpm=\"{:.2}\" Tonality=\"{}\" TotalTime=\"{}\" Rating=\"{}\" Location=\"{}\"/>\n",
            i + 1,
            esc(&p.title),
            esc(&p.artist),
            esc(&p.album),
            esc(&p.genre),
            esc(&p.label),
            p.year.unwrap_or(0),
            bpm(t),
            esc(&keys::display(&p.key, Notation::Musical)),
            t.info.duration.round() as u64,
            stars,
            esc(&file_url(&t.path)),
        );
    }
    x += "  </COLLECTION>\n  <PLAYLISTS>\n    <NODE Type=\"0\" Name=\"ROOT\" Count=\"1\">\n";
    x += &format!("      <NODE Name=\"{}\" Type=\"1\" KeyType=\"0\" Entries=\"{}\">\n", esc(name), tracks.len());
    for i in 0..tracks.len() {
        x += &format!("        <TRACK Key=\"{}\"/>\n", i + 1);
    }
    x += "      </NODE>\n    </NODE>\n  </PLAYLISTS>\n</DJ_PLAYLISTS>\n";
    x
}

/// Traktor's location: the volume, then each folder as "/:name", then the file.
/// On a Mac the system disk is the volume "Macintosh HD" and others are under /Volumes.
fn traktor_location(path: &str) -> (String, String, String) {
    let p = Path::new(path);
    let file = p.file_name().map(|f| f.to_string_lossy().to_string()).unwrap_or_default();
    let dir = p.parent().unwrap_or(Path::new("/")).to_string_lossy().replace('\\', "/");
    // Windows: "C:/Music" → volume "C:", folders "/Music".
    let (volume, folders) = if dir.len() >= 2 && dir.as_bytes()[1] == b':' {
        (dir[..2].to_string(), dir[2..].to_string())
    } else {
        (String::new(), dir)
    };
    let mut d = String::from("/:");
    for part in folders.split('/').filter(|s| !s.is_empty()) {
        d += &format!("{part}/:");
    }
    (volume, d, file)
}

/// A Traktor collection.nml holding these tracks and one playlist of them. Import it in
/// Traktor with File → Import Collection, or drag it onto the Playlists folder.
pub fn traktor_nml(name: &str, tracks: &[&TrackItem]) -> String {
    let mut x = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"no\" ?>\n<NML VERSION=\"19\"><HEAD COMPANY=\"www.native-instruments.com\" PROGRAM=\"Traktor\"></HEAD>\n");
    x += &format!("<COLLECTION ENTRIES=\"{}\">\n", tracks.len());
    let mut keys = vec![];
    for t in tracks {
        let p = &t.proposed;
        let (volume, dir, file) = traktor_location(&t.path);
        keys.push(format!("{volume}{dir}{file}"));
        x += &format!(
            "<ENTRY TITLE=\"{}\" ARTIST=\"{}\"><LOCATION DIR=\"{}\" FILE=\"{}\" VOLUME=\"{}\"></LOCATION><ALBUM TITLE=\"{}\"></ALBUM><INFO GENRE=\"{}\" LABEL=\"{}\" KEY=\"{}\" PLAYTIME=\"{}\" RANKING=\"{}\"></INFO><TEMPO BPM=\"{:.6}\" BPM_QUALITY=\"100\"></TEMPO></ENTRY>\n",
            esc(&p.title),
            esc(&p.artist),
            esc(&dir),
            esc(&file),
            esc(&volume),
            esc(&p.album),
            esc(&p.genre),
            esc(&p.label),
            esc(&keys::display(&p.key, Notation::Musical)),
            t.info.duration.round() as u64,
            if t.favorite { 255 } else { 0 },
            bpm(t),
        );
    }
    x += "</COLLECTION>\n<PLAYLISTS><NODE TYPE=\"FOLDER\" NAME=\"$ROOT\"><SUBNODES COUNT=\"1\">\n";
    x += &format!("<NODE TYPE=\"PLAYLIST\" NAME=\"{}\"><PLAYLIST ENTRIES=\"{}\" TYPE=\"LIST\" UUID=\"deckprep\">\n", esc(name), tracks.len());
    for k in keys {
        x += &format!("<ENTRY><PRIMARYKEY TYPE=\"TRACK\" KEY=\"{}\"></PRIMARYKEY></ENTRY>\n", esc(&k));
    }
    x += "</PLAYLIST></NODE>\n</SUBNODES></NODE></PLAYLISTS></NML>\n";
    x
}

fn field(tag: &[u8; 4], data: &[u8]) -> Vec<u8> {
    let mut v = tag.to_vec();
    v.extend((data.len() as u32).to_be_bytes());
    v.extend(data);
    v
}

fn utf16(s: &str) -> Vec<u8> {
    s.encode_utf16().flat_map(|u| u.to_be_bytes()).collect()
}

/// A Serato crate of these tracks. Serato stores paths from the root of the drive the
/// `_Serato_` folder is on; `volume_root` is that drive ("/Volumes/STICK", or "/").
pub fn serato_crate(tracks: &[&TrackItem], volume_root: &Path) -> Vec<u8> {
    let mut b = field(b"vrsn", &utf16("1.0/Serato ScratchLive Crate"));
    for t in tracks {
        let p = PathBuf::from(&t.path);
        let rel = p.strip_prefix(volume_root).unwrap_or(&p).to_string_lossy().trim_start_matches('/').to_string();
        b.extend(field(b"otrk", &field(b"ptrk", &utf16(&rel))));
    }
    b
}

/// Where a crate called `name` goes: `_Serato_/Subcrates/NAME.crate`, with " / " as Serato's "%%".
pub fn serato_crate_path(serato: &Path, name: &str) -> PathBuf {
    let safe: String = name.replace(" / ", "%%").chars().map(|c| if matches!(c, '/' | '\\' | ':') { '-' } else { c }).collect();
    serato.join("Subcrates").join(format!("{safe}.crate"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::import;

    fn track(path: &str, title: &str, key: &str) -> TrackItem {
        let mut t: TrackItem = serde_json::from_value(serde_json::json!({
            "id": path.trim_start_matches('/'), "path": path, "stickPath": path, "fileName": "x.mp3", "folder": "", "status": "new",
            "info": { "format": "mp3", "duration": 312.4, "sampleRate": 44100, "bitDepth": 16, "bitrate": 320, "lossless": false, "size": 1 },
            "current": {}, "proposed": {}, "currentArt": null, "proposedArt": null, "analysis": null, "candidates": [],
            "pdbId": null, "fixExtension": null, "skip": false, "error": null
        }))
        .unwrap();
        t.proposed.title = title.into();
        t.proposed.artist = "Nadia & Vell".into();
        t.proposed.key = key.into();
        t.proposed.bpm = Some(122.0);
        t
    }

    #[test]
    fn rekordbox_reads_it_back() {
        let a = track("/Volumes/DEMO/House/Low Tide.flac", "Low Tide", "8A");
        let b = track("/Volumes/DEMO/House/Brass <Hour>.mp3", "Brass <Hour>", "9B");
        let c = import::rekordbox::parse(&rekordbox_xml("Gigs / Friday", &[&a, &b])).unwrap();
        assert_eq!(c.entries.len(), 2);
        assert_eq!(c.entries[1].path.as_deref(), Some(Path::new("/Volumes/DEMO/House/Brass <Hour>.mp3")));
        assert_eq!(c.entries[0].tags.key, "8A");
        assert_eq!(c.entries[0].tags.artist, "Nadia & Vell");
        assert_eq!(c.lists.len(), 1);
        assert_eq!(c.lists[0].keys.len(), 2);
    }

    #[test]
    fn traktor_reads_it_back() {
        let a = track("/Volumes/DEMO/Techno/Iron Lung.flac", "Iron Lung", "7A");
        let c = import::traktor::parse(&traktor_nml("Friday", &[&a])).unwrap();
        assert_eq!(c.entries.len(), 1);
        assert_eq!(c.entries[0].path.as_deref(), Some(Path::new("/Volumes/DEMO/Techno/Iron Lung.flac")));
        assert_eq!(c.lists[0].keys, vec![c.entries[0].key.clone()]);
    }

    #[test]
    fn serato_reads_it_back() {
        let a = track("/Volumes/DEMO/House/Low Tide.flac", "Low Tide", "8A");
        let b = serato_crate(&[&a], Path::new("/Volumes/DEMO"));
        assert_eq!(import::serato::parse_crate(&b), vec!["House/Low Tide.flac".to_string()]);
        assert_eq!(serato_crate_path(Path::new("/S"), "Gigs / Friday"), PathBuf::from("/S/Subcrates/Gigs%%Friday.crate"));
    }
}
