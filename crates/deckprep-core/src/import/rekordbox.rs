//! rekordbox's XML export (File → Export Collection in xml format): the collection with
//! tags, rating and cue points, and the playlist tree.

use super::{percent_decode, Collection, Entry, List};
use crate::keys;
use crate::model::{CuePoint, Tags};
use roxmltree::{Document, Node};
use std::path::PathBuf;

/// "file://localhost/Users/me/Music/a%20b.mp3" → "/Users/me/Music/a b.mp3";
/// "file://localhost/C:/Music/a.mp3" → "C:/Music/a.mp3".
fn location(s: &str) -> Option<PathBuf> {
    let rest = s.strip_prefix("file://localhost").or_else(|| s.strip_prefix("file://"))?;
    let path = percent_decode(rest);
    let windows = path.len() > 2 && path.as_bytes()[0] == b'/' && path.as_bytes()[2] == b':';
    Some(PathBuf::from(if windows { path[1..].to_string() } else { path }))
}

fn attr(n: Node, name: &str) -> String {
    n.attribute(name).unwrap_or("").trim().to_string()
}

fn num<T: std::str::FromStr>(n: Node, name: &str) -> Option<T> {
    n.attribute(name).and_then(|v| v.trim().parse().ok())
}

fn entry(t: Node) -> Entry {
    let tags = Tags {
        title: attr(t, "Name"),
        artist: attr(t, "Artist"),
        album: attr(t, "Album"),
        genre: attr(t, "Genre"),
        label: attr(t, "Label"),
        remixer: attr(t, "Remixer"),
        comment: attr(t, "Comments"),
        year: num::<u16>(t, "Year").filter(|y| *y > 0),
        track_number: num::<u32>(t, "TrackNumber").filter(|n| *n > 0),
        disc_number: num::<u32>(t, "DiscNumber").filter(|n| *n > 0),
        bpm: num::<f64>(t, "AverageBpm").filter(|b| *b > 0.0).map(|b| (b * 100.0).round() / 100.0),
        key: keys::to_camelot(&attr(t, "Tonality")).unwrap_or_default(),
        ..Default::default()
    };
    // Hot cues are Num 0–7 (A–H); memory cues are Num -1. Times are in seconds.
    let cues = t
        .children()
        .filter(|c| c.has_tag_name("POSITION_MARK"))
        .filter_map(|c| {
            let start: f64 = num(c, "Start")?;
            let n: i32 = num(c, "Num").unwrap_or(-1);
            let end: Option<f64> = if attr(c, "Type") == "4" { num(c, "End") } else { None };
            Some(CuePoint { slot: if (0..8).contains(&n) { n as u32 + 1 } else { 0 }, ms: (start * 1000.0).round() as u32, loop_end_ms: end.map(|e| (e * 1000.0).round() as u32), comment: attr(c, "Name"), color: 0 })
        })
        .collect();
    Entry {
        key: attr(t, "TrackID"),
        path: t.attribute("Location").and_then(location),
        tags,
        duration: num::<f64>(t, "TotalTime"),
        cues,
        // 0, 51, 102, 153, 204, 255 for no stars to five.
        stars: (num::<u32>(t, "Rating").unwrap_or(0) / 51).min(5) as u8,
    }
}

/// Playlists (Type 1) under folders (Type 0), named with their folders.
fn lists(node: Node, prefix: &str, by_location: &std::collections::HashMap<String, String>, out: &mut Vec<List>) {
    for n in node.children().filter(|c| c.has_tag_name("NODE")) {
        let name = attr(n, "Name");
        let full = if prefix.is_empty() { name.clone() } else { format!("{prefix} / {name}") };
        if attr(n, "Type") == "1" {
            // KeyType 0: TrackID; 1: Location.
            let by_loc = attr(n, "KeyType") == "1";
            let keys = n
                .children()
                .filter(|c| c.has_tag_name("TRACK"))
                .filter_map(|c| c.attribute("Key"))
                .filter_map(|k| if by_loc { by_location.get(k).cloned() } else { Some(k.to_string()) })
                .collect();
            out.push(List { name: full, keys });
        } else {
            lists(n, if name == "ROOT" && prefix.is_empty() { "" } else { &full }, by_location, out);
        }
    }
}

pub fn parse(xml: &str) -> Result<Collection, String> {
    let doc = Document::parse(xml).map_err(|e| format!("This isn't a rekordbox XML file: {e}"))?;
    let root = doc.root_element();
    if !root.has_tag_name("DJ_PLAYLISTS") {
        return Err("This isn't a rekordbox XML file. In rekordbox, choose File → Export Collection in xml format.".into());
    }
    let collection = root.children().find(|c| c.has_tag_name("COLLECTION"));
    let tracks: Vec<Node> = collection.map(|c| c.children().filter(|t| t.has_tag_name("TRACK")).collect()).unwrap_or_default();
    let entries: Vec<Entry> = tracks.iter().map(|t| entry(*t)).collect();
    let by_location = tracks.iter().map(|t| (attr(*t, "Location"), attr(*t, "TrackID"))).collect();
    let mut out = vec![];
    if let Some(p) = root.children().find(|c| c.has_tag_name("PLAYLISTS")) {
        lists(p, "", &by_location, &mut out);
    }
    Ok(Collection { app: "rekordbox".into(), entries, lists: out })
}

#[cfg(test)]
mod tests {
    use super::*;

    const XML: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<DJ_PLAYLISTS Version="1.0.0">
  <PRODUCT Name="rekordbox" Version="6.8.5" Company="AlphaTheta"/>
  <COLLECTION Entries="2">
    <TRACK TrackID="11" Name="Low Tide Signals" Artist="Nadia Vell" Album="Harbour Lights" Genre="Deep House" Kind="FLAC File"
      TotalTime="110" Year="2023" AverageBpm="122.00" Rating="255" Tonality="Am" Label="Demo Records"
      Location="file://localhost/Users/me/Music/House/Nadia%20Vell%20-%20Low%20Tide%20Signals.flac">
      <TEMPO Inizio="0.025" Bpm="122.00" Metro="4/4" Battito="1"/>
      <POSITION_MARK Name="Drop" Type="0" Start="31.475" Num="0" Red="40" Green="226" Blue="20"/>
      <POSITION_MARK Name="" Type="4" Start="62.950" End="70.819" Num="1"/>
      <POSITION_MARK Name="" Type="0" Start="0.025" Num="-1"/>
    </TRACK>
    <TRACK TrackID="12" Name="Iron Lung" Artist="Halden" Rating="102" TotalTime="103" Tonality="8A"
      Location="file://localhost/C:/Music/Halden%20-%20Iron%20Lung.mp3"/>
  </COLLECTION>
  <PLAYLISTS>
    <NODE Type="0" Name="ROOT" Count="2">
      <NODE Name="Gigs" Type="0" Count="1">
        <NODE Name="Friday" Type="1" KeyType="0" Entries="2"><TRACK Key="12"/><TRACK Key="11"/></NODE>
      </NODE>
      <NODE Name="By Location" Type="1" KeyType="1" Entries="1"><TRACK Key="file://localhost/C:/Music/Halden%20-%20Iron%20Lung.mp3"/></NODE>
    </NODE>
  </PLAYLISTS>
</DJ_PLAYLISTS>"#;

    #[test]
    fn reads_tracks_cues_and_playlists() {
        let c = parse(XML).unwrap();
        assert_eq!(c.entries.len(), 2);
        let a = &c.entries[0];
        assert_eq!(a.path.as_deref(), Some(std::path::Path::new("/Users/me/Music/House/Nadia Vell - Low Tide Signals.flac")));
        assert_eq!((a.tags.key.as_str(), a.tags.bpm, a.stars, a.duration), ("8A", Some(122.0), 5, Some(110.0)));
        assert_eq!(a.cues.len(), 3);
        assert_eq!((a.cues[0].slot, a.cues[0].ms, a.cues[0].comment.as_str()), (1, 31_475, "Drop"));
        assert_eq!((a.cues[1].slot, a.cues[1].loop_end_ms), (2, Some(70_819)));
        assert_eq!(a.cues[2].slot, 0);
        assert_eq!(c.entries[1].path.as_deref(), Some(std::path::Path::new("C:/Music/Halden - Iron Lung.mp3")));
        assert_eq!(c.entries[1].stars, 2);
        assert_eq!(c.lists, vec![List { name: "Gigs / Friday".into(), keys: vec!["12".into(), "11".into()] }, List { name: "By Location".into(), keys: vec!["12".into()] }]);
    }

    #[test]
    fn says_what_to_export() {
        assert!(parse("<NML/>").unwrap_err().contains("Export Collection"));
    }
}
