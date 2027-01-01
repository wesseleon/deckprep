//! The data the app shows and edits: one `TrackItem` per audio file.

use serde::{Deserialize, Serialize};

/// Tag fields the app reads, proposes and writes.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Tags {
    pub title: String,
    pub artist: String,
    pub album_artist: String,
    pub album: String,
    pub track_number: Option<u32>,
    pub disc_number: Option<u32>,
    pub genre: String,
    pub year: Option<u16>,
    pub label: String,
    pub remixer: String,
    pub comment: String,
    pub isrc: String,
    /// Beats per minute, two decimals.
    pub bpm: Option<f64>,
    /// Always Camelot ("8A") inside the app; converted on write if the user
    /// prefers musical notation.
    pub key: String,
}

/// A cover picture kept in the app's cache folder.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Artwork {
    /// Full-size JPEG in the cache (at most 1400 px).
    pub path: String,
    /// 240 px thumbnail for the list.
    pub thumb: String,
    pub width: u32,
    pub height: u32,
    /// Where it came from: "file", "deezer", "itunes", "spotify", "soundcloud", "manual".
    pub source: String,
}

/// What the audio analysis found.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Analysis {
    pub bpm: f64,
    /// First downbeat in seconds.
    pub grid_start: f64,
    /// Camelot.
    pub key: String,
    pub beat_confidence: f64,
    pub key_confidence: f64,
    pub lufs: Option<f64>,
    pub energy: u8,
    pub duration: f64,
    /// Highest sample level, dBFS. None for analyses from before the quality checks.
    #[serde(default)]
    pub peak_db: Option<f64>,
    /// Where the highs stop sharply, when they do (an encoder's low-pass).
    #[serde(default)]
    pub cutoff_hz: Option<f64>,
    #[serde(default)]
    pub issues: Vec<crate::quality::Issue>,
}

/// Technical facts about the file, from its headers.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioInfo {
    pub duration: f64,
    pub bitrate: u32,
    pub sample_rate: u32,
    pub bit_depth: u16,
    pub size: u64,
    /// What the file really holds: "flac", "wav", "aiff", "alac", "aac", "mp3".
    #[serde(default)]
    pub format: String,
    #[serde(default)]
    pub lossless: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Status {
    /// In the stick's library with analysis files, and the file is unchanged.
    Ready,
    /// Not in the stick's library yet.
    New,
    /// In the library, but the file changed since (size differs) or its analysis is missing.
    Outdated,
}

/// A metadata match proposed for a track.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Candidate {
    /// "deezer", "itunes", "spotify", "soundcloud".
    pub source: String,
    pub tags: Tags,
    pub duration: Option<f64>,
    pub artwork_url: Option<String>,
    /// 0–1, how sure the matcher is.
    pub score: f64,
    pub url: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrackItem {
    /// Stable id: the path relative to the library root, with forward slashes.
    pub id: String,
    /// Absolute path on disk.
    pub path: String,
    /// Path as players see it: "/Disco/track.mp3".
    pub stick_path: String,
    pub file_name: String,
    /// Top-level folder, used for folder playlists ("" for files in the root).
    pub folder: String,
    pub status: Status,
    pub info: AudioInfo,
    /// Tags as they are in the file now.
    pub current: Tags,
    /// Tags as they will be written. Starts as a copy of `current`.
    pub proposed: Tags,
    pub current_art: Option<Artwork>,
    /// Replacement artwork, when one was found or picked.
    pub proposed_art: Option<Artwork>,
    pub analysis: Option<Analysis>,
    pub candidates: Vec<Candidate>,
    /// Row id in the stick's export.pdb, when it is in there.
    pub pdb_id: Option<u32>,
    /// The extension the file's content calls for, when its name says
    /// otherwise (an AAC file named .flac, say). Players pick the decoder by
    /// extension, so such files don't load until renamed.
    pub fix_extension: Option<String>,
    /// The output format this file will be converted to on export, if any.
    #[serde(default)]
    pub convert_to: Option<String>,
    /// User excluded this file from the export.
    pub skip: bool,
    pub error: Option<String>,
    /// Hot and memory cues as the stick has them now.
    #[serde(default)]
    pub current_cues: Vec<CuePoint>,
    /// Cues as they will be written. Starts as a copy of `current_cues`.
    #[serde(default)]
    pub cues: Vec<CuePoint>,
    /// A favourite: written as five stars and a "Favourites" playlist, which Pioneer and
    /// Engine DJ players both show. Read back from the stick's five-star rating.
    #[serde(default)]
    pub favorite: bool,
    /// Whether the stick has it as a favourite now.
    #[serde(default)]
    pub current_favorite: bool,
    /// The stick's analysis file for this track ("/PIONEER/USBANLZ/…/ANLZ0000.DAT"), when it has one.
    #[serde(default)]
    pub analyze_path: String,
    /// A sample (a sound, loop or tool) rather than a track: kept out of sets,
    /// crates and folder playlists, and put in a "Samples" playlist on the stick.
    #[serde(default)]
    pub sample: bool,
    /// Whether the stick has it in its "Samples" playlist now.
    #[serde(default)]
    pub current_sample: bool,
}

/// A cue point: hot cue A–H (slot 1–8) or a memory cue (slot 0).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct CuePoint {
    pub slot: u32,
    pub ms: u32,
    pub loop_end_ms: Option<u32>,
    pub comment: String,
    /// rekordbox palette index, 0 = the player's own colour.
    pub color: u8,
}

impl CuePoint {
    pub fn from_anlz(c: &cdj_export::anlz::Cue) -> Self {
        CuePoint { slot: c.hot, ms: c.ms, loop_end_ms: c.loop_end_ms, comment: c.comment.clone(), color: c.color }
    }
    pub fn to_anlz(&self) -> cdj_export::anlz::Cue {
        cdj_export::anlz::Cue { hot: self.slot, ms: self.ms, loop_end_ms: self.loop_end_ms, comment: self.comment.clone(), color: self.color }
    }
}

impl TrackItem {
    /// Whether applying would change anything for this track.
    pub fn has_changes(&self) -> bool {
        self.status != Status::Ready || self.current != self.proposed || self.cues != self.current_cues || self.proposed_art.is_some() || self.fix_extension.is_some() || self.convert_to.is_some() || self.favorite != self.current_favorite || self.sample != self.current_sample
    }
}

/// A playlist imported from a streaming service or made from a folder.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Playlist {
    pub id: String,
    pub name: String,
    /// "folder", "spotify", "soundcloud", "stick".
    pub source: String,
    pub url: Option<String>,
    /// Track ids (`TrackItem::id`) in playlist order.
    pub track_ids: Vec<String>,
    /// Remote tracks no local file matched.
    pub missing: Vec<RemoteTrack>,
}

/// A track as a streaming service lists it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoteTrack {
    pub source: String,
    pub tags: Tags,
    pub duration: Option<f64>,
    pub artwork_url: Option<String>,
    pub url: Option<String>,
}
