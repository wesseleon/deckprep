//! Traktor's `collection.nml`: entries with tags, ranking and cue points, and the
//! playlist tree. Traktor names files by volume, a ":"-separated folder and the file name.

use super::{Collection, Entry, List};
use crate::keys;
use crate::model::{CuePoint, Tags};
use roxmltree::{Document, Node};
use std::path::PathBuf;

fn child<'a>(n: Node<'a, 'a>, tag: &str) -> Option<Node<'a, 'a>> {
    n.children().find(|c| c.has_tag_name(tag))
}

fn attr(n: Option<Node>, name: &str) -> String {
    n.and_then(|n| n.attribute(name)).unwrap_or("").trim().to_string()
}

fn num<T: std::str::FromStr>(n: Option<Node>, name: &str) -> Option<T> {
    n.and_then(|n| n.attribute(name)).and_then(|v| v.trim().parse().ok())
}

/// Traktor's key number: 0–11 are C to B major, 12–23 C to B minor.
fn musical_key(v: u32) -> Option<String> {
    (v < 24).then(|| keys::camelot_of((v % 12) as i32, v >= 12).to_string())
}

/// (playlist key, path on disk). The key is how Traktor's playlists refer to the entry.
fn location(loc: Option<Node>) -> Option<(String, PathBuf)> {
    let (volume, dir, file) = (attr(loc, "VOLUME"), attr(loc, "DIR"), attr(loc, "FILE"));
    if file.is_empty() {
        return None;
    }
    let folders = dir.replace("/:", "/");
    // Windows volumes are drive letters ("C:"); on a Mac the volume name isn't part of the path
    // for the system disk, and other disks are under /Volumes.
    let path = if volume.ends_with(':') { format!("{volume}{folders}{file}") } else { format!("{folders}{file}") };
    Some((format!("{volume}{dir}{file}"), PathBuf::from(path)))
}

fn entry(e: Node) -> Option<Entry> {
    let (key, path) = location(child(e, "LOCATION"))?;
    let info = child(e, "INFO");
    let album = child(e, "ALBUM");
    let key_text = attr(info, "KEY");
    let tags = Tags {
        title: e.attribute("TITLE").unwrap_or("").trim().into(),
        artist: e.attribute("ARTIST").unwrap_or("").trim().into(),
        album: attr(album, "TITLE"),
        track_number: num::<u32>(album, "TRACK").filter(|n| *n > 0),
        genre: attr(info, "GENRE"),
        label: attr(info, "LABEL"),
        comment: attr(info, "COMMENT"),
        remixer: attr(info, "REMIXER"),
        year: attr(info, "RELEASE_DATE").split('/').next().and_then(|y| y.parse().ok()).filter(|y: &u16| *y > 0),
        bpm: num::<f64>(child(e, "TEMPO"), "BPM").filter(|b| *b > 0.0).map(|b| (b * 100.0).round() / 100.0),
        key: num::<u32>(child(e, "MUSICAL_KEY"), "VALUE").and_then(musical_key).or_else(|| keys::to_camelot(&key_text)).unwrap_or_default(),
        ..Default::default()
    };
    // TYPE 0 cue, 1 fade in, 2 fade out, 3 load, 4 beat grid, 5 loop. HOTCUE -1 or 0–7. Times in ms.
    let cues = e
        .children()
        .filter(|c| c.has_tag_name("CUE_V2"))
        .filter_map(|c| {
            let kind: u32 = num(Some(c), "TYPE").unwrap_or(0);
            if kind == 4 {
                return None;
            }
            let start: f64 = num(Some(c), "START")?;
            let hot: i32 = num(Some(c), "HOTCUE").unwrap_or(-1);
            let len: f64 = num(Some(c), "LEN").unwrap_or(0.0);
            let name = attr(Some(c), "NAME");
            Some(CuePoint {
                slot: if (0..8).contains(&hot) { hot as u32 + 1 } else { 0 },
                ms: start.max(0.0).round() as u32,
                loop_end_ms: (kind == 5 && len > 0.0).then(|| (start + len).round() as u32),
                comment: if name == "n.n." { String::new() } else { name },
                color: 0,
            })
        })
        .collect();
    Some(Entry {
        key,
        path: Some(path),
        tags,
        duration: num::<f64>(info, "PLAYTIME_FLOAT").or(num(info, "PLAYTIME")),
        cues,
        stars: (num::<u32>(info, "RANKING").unwrap_or(0) / 51).min(5) as u8,
    })
}

fn lists(node: Node, prefix: &str, out: &mut Vec<List>) {
    for n in node.children().filter(|c| c.has_tag_name("NODE")) {
        let name = attr(Some(n), "NAME");
        let full = if prefix.is_empty() || prefix == "$ROOT" { name.clone() } else { format!("{prefix} / {name}") };
        match attr(Some(n), "TYPE").as_str() {
            "PLAYLIST" => {
                let keys = child(n, "PLAYLIST")
                    .map(|p| p.descendants().filter(|d| d.has_tag_name("PRIMARYKEY")).filter_map(|k| k.attribute("KEY").map(str::to_string)).collect())
                    .unwrap_or_default();
                // Traktor's own lists: the preparation list and the history are not playlists to bring along.
                if !name.starts_with('_') {
                    out.push(List { name: full, keys });
                }
            }
            "FOLDER" => {
                if let Some(sub) = child(n, "SUBNODES") {
                    lists(sub, if name == "$ROOT" { "" } else { &full }, out);
                }
            }
            _ => {}
        }
    }
}

pub fn parse(xml: &str) -> Result<Collection, String> {
    let doc = Document::parse(xml).map_err(|e| format!("This isn't a Traktor collection: {e}"))?;
    let root = doc.root_element();
    if !root.has_tag_name("NML") {
        return Err("This isn't a Traktor collection (collection.nml).".into());
    }
    let entries = child(root, "COLLECTION").map(|c| c.children().filter(|e| e.has_tag_name("ENTRY")).filter_map(entry).collect()).unwrap_or_default();
    let mut out = vec![];
    if let Some(p) = child(root, "PLAYLISTS") {
        lists(p, "", &mut out);
    }
    Ok(Collection { app: "traktor".into(), entries, lists: out })
}

#[cfg(test)]
mod tests {
    use super::*;

    const NML: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="no" ?>
<NML VERSION="19"><HEAD COMPANY="www.native-instruments.com" PROGRAM="Traktor"></HEAD>
<COLLECTION ENTRIES="2">
<ENTRY MODIFIED_DATE="2024/3/1" TITLE="Concrete Garden" ARTIST="KRSNA Unit">
<LOCATION DIR="/:Users/:me/:Music/:Techno/:" FILE="KRSNA Unit - Concrete Garden.wav" VOLUME="Macintosh HD" VOLUMEID="Macintosh HD"></LOCATION>
<ALBUM TRACK="2" TITLE="Concrete Garden"></ALBUM>
<INFO BITRATE="1411200" GENRE="Techno" LABEL="Demo Records" KEY="9m" PLAYTIME="102" PLAYTIME_FLOAT="102.400" RANKING="255" RELEASE_DATE="2024/1/1"></INFO>
<TEMPO BPM="132.000061" BPM_QUALITY="100.000000"></TEMPO>
<MUSICAL_KEY VALUE="16"></MUSICAL_KEY>
<CUE_V2 NAME="AutoGrid" DISPL_ORDER="0" TYPE="4" START="12.3" LEN="0" REPEATS="-1" HOTCUE="0"></CUE_V2>
<CUE_V2 NAME="Drop" DISPL_ORDER="0" TYPE="0" START="29100.5" LEN="0" REPEATS="-1" HOTCUE="1"></CUE_V2>
<CUE_V2 NAME="n.n." DISPL_ORDER="0" TYPE="5" START="58200" LEN="7272.7" REPEATS="-1" HOTCUE="-1"></CUE_V2>
</ENTRY>
<ENTRY TITLE="Undertow" ARTIST="Sable Cartel">
<LOCATION DIR="/:Music/:" FILE="Undertow.mp3" VOLUME="E:" VOLUMEID="1234"></LOCATION>
<INFO RANKING="153" PLAYTIME="77"></INFO>
</ENTRY>
</COLLECTION>
<PLAYLISTS><NODE TYPE="FOLDER" NAME="$ROOT"><SUBNODES COUNT="3">
<NODE TYPE="PLAYLIST" NAME="_LOOPS"><PLAYLIST ENTRIES="0" TYPE="LIST" UUID="a"></PLAYLIST></NODE>
<NODE TYPE="FOLDER" NAME="Gigs"><SUBNODES COUNT="1">
<NODE TYPE="PLAYLIST" NAME="Peak"><PLAYLIST ENTRIES="2" TYPE="LIST" UUID="b">
<ENTRY><PRIMARYKEY TYPE="TRACK" KEY="E:/:Music/:Undertow.mp3"></PRIMARYKEY></ENTRY>
<ENTRY><PRIMARYKEY TYPE="TRACK" KEY="Macintosh HD/:Users/:me/:Music/:Techno/:KRSNA Unit - Concrete Garden.wav"></PRIMARYKEY></ENTRY>
</PLAYLIST></NODE></SUBNODES></NODE>
</SUBNODES></NODE></PLAYLISTS></NML>"#;

    #[test]
    fn reads_entries_cues_and_playlists() {
        let c = parse(NML).unwrap();
        assert_eq!(c.entries.len(), 2);
        let a = &c.entries[0];
        assert_eq!(a.path.as_deref(), Some(std::path::Path::new("/Users/me/Music/Techno/KRSNA Unit - Concrete Garden.wav")));
        // Value 16 is E minor: 9A.
        assert_eq!((a.tags.key.as_str(), a.tags.bpm, a.tags.year, a.stars), ("9A", Some(132.0), Some(2024), 5));
        assert_eq!(a.cues.len(), 2, "the grid marker is left out");
        assert_eq!((a.cues[0].slot, a.cues[0].ms, a.cues[0].comment.as_str()), (2, 29_101, "Drop"));
        assert_eq!((a.cues[1].slot, a.cues[1].loop_end_ms, a.cues[1].comment.as_str()), (0, Some(65_473), ""));
        assert_eq!(c.entries[1].path.as_deref(), Some(std::path::Path::new("E:/Music/Undertow.mp3")));
        assert_eq!(c.entries[1].stars, 3);
        assert_eq!(c.lists.len(), 1);
        assert_eq!(c.lists[0].name, "Gigs / Peak");
        assert_eq!(c.lists[0].keys, vec![c.entries[1].key.clone(), c.entries[0].key.clone()]);
    }
}
