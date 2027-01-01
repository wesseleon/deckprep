//! App settings (a JSON file in the config folder) and secrets (the OS
//! keychain: macOS Keychain, Windows Credential Manager, Secret Service on
//! Linux).

use deckprep_core::convert;
use deckprep_core::export::Layout;
use deckprep_core::keys::Notation;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    /// None = save changes on the stick or folder that's open.
    pub destination: Option<String>,
    pub layout: Layout,
    pub write_tags: bool,
    pub embed_artwork: bool,
    pub key_notation: Notation,
    pub folder_playlists: bool,
    pub retire_one_library: bool,
    pub engine_library: bool,
    pub rename: bool,
    pub file_pattern: String,
    pub folder_pattern: String,
    /// One output format for every file (FLAC, WAV, AIFF, MP3 or keep).
    pub output: convert::Options,
    pub min_bpm: f64,
    pub max_bpm: f64,
    pub round_bpm: bool,
    /// Apply a found match without asking when it's at least this sure (0–1).
    pub auto_apply_score: f64,
    pub ai_model: String,
    /// claude, openai, gemini, mistral, openrouter, ollama, lmstudio, omlx or custom.
    pub ai_provider: String,
    /// For OpenAI-compatible providers.
    pub ai_base_url: String,
    /// "system", "light" or "dark".
    pub theme: String,
    pub check_updates: bool,
    /// macOS 26+: Liquid Glass behind the sidebar and toolbar.
    pub glass: bool,
    /// "system" (the Mac's accent colour), or blue, purple, pink, red, orange, yellow, green, graphite.
    pub accent: String,
    /// Look up details, covers and playlists online (Deezer, Apple Music, Spotify, SoundCloud).
    pub online: bool,
    pub spotify_client_id: String,
    pub soundcloud_client_id: String,
    /// The user's public SoundCloud profile, such as "https://soundcloud.com/name".
    pub soundcloud_profile: String,
    pub recent: Vec<String>,
    /// Sets, gigs, smart crates and mix points. Off hides them everywhere.
    pub planner: bool,
    /// The track list's optional columns that are shown, in order (see COLUMNS in TrackTable.tsx).
    pub columns: Vec<String>,
    /// Inspector sections that are hidden ("album", "more", "cues", "analysis", "loudness", "quality", "file", …).
    pub inspector_hidden: Vec<String>,
    /// Linked sticks: pairs that sync with each other when both are plugged in.
    pub links: Vec<Link>,
}

/// Two sticks that keep each other up to date, by the ids saved on them (sync.rs).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Link {
    pub a: String,
    pub b: String,
    /// Their names when linked, to show when one isn't plugged in.
    pub a_name: String,
    pub b_name: String,
    /// Seconds since 1970 of the last sync.
    pub synced: Option<u64>,
}

/// The columns a new install shows.
pub const DEFAULT_COLUMNS: [&str; 8] = ["album", "genre", "bpm", "key", "energy", "lufs", "duration", "format"];

impl Default for Settings {
    fn default() -> Self {
        Settings {
            destination: None,
            layout: Layout::KeepFolders,
            write_tags: true,
            embed_artwork: true,
            key_notation: Notation::Camelot,
            folder_playlists: true,
            retire_one_library: true,
            engine_library: false,
            output: convert::Options::default(),
            min_bpm: 85.0,
            max_bpm: 175.0,
            round_bpm: true,
            auto_apply_score: 0.9,
            ai_model: deckprep_core::ai::DEFAULT_MODEL.to_string(),
            // On the Mac, Apple Intelligence: on the device, no key needed.
            ai_provider: if cfg!(target_os = "macos") { "apple" } else { "claude" }.into(),
            rename: false,
            file_pattern: deckprep_core::export::DEFAULT_FILE_PATTERN.into(),
            folder_pattern: deckprep_core::export::DEFAULT_FOLDER_PATTERN.into(),
            ai_base_url: String::new(),
            theme: "system".into(),
            check_updates: true,
            glass: true,
            accent: "system".into(),
            online: true,
            spotify_client_id: String::new(),
            soundcloud_client_id: String::new(),
            soundcloud_profile: String::new(),
            recent: vec![],
            planner: true,
            columns: DEFAULT_COLUMNS.iter().map(|c| c.to_string()).collect(),
            inspector_hidden: vec![],
            links: vec![],
        }
    }
}

impl Settings {
    pub fn export_options(&self) -> deckprep_core::export::Options {
        deckprep_core::export::Options {
            destination: self.destination.as_ref().filter(|d| !d.is_empty()).map(PathBuf::from),
            layout: self.layout,
            write_tags: self.write_tags,
            embed_artwork: self.embed_artwork,
            key_notation: self.key_notation,
            folder_playlists: self.folder_playlists,
            retire_one_library: self.retire_one_library,
            engine_library: self.engine_library,
            analysis: self.analysis_options(),
            convert: self.output,
            rename: self.rename,
            file_pattern: self.file_pattern.clone(),
            folder_pattern: self.folder_pattern.clone(),
        }
    }

    pub fn analysis_options(&self) -> deckprep_core::analyze::Options {
        deckprep_core::analyze::Options { min_bpm: self.min_bpm, max_bpm: self.max_bpm, round_bpm: self.round_bpm }
    }
}

fn path() -> PathBuf {
    dirs::config_dir().unwrap_or_else(std::env::temp_dir).join("Deckprep").join("settings.json")
}

pub fn load() -> Settings {
    std::fs::read(path()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

pub fn save(s: &Settings) -> Result<(), String> {
    let p = path();
    std::fs::create_dir_all(p.parent().unwrap()).map_err(|e| e.to_string())?;
    std::fs::write(p, serde_json::to_vec_pretty(s).unwrap()).map_err(|e| e.to_string())
}

pub fn cache_dir() -> PathBuf {
    dirs::cache_dir().unwrap_or_else(std::env::temp_dir).join("Deckprep")
}

/// Names of the secrets the app keeps.
pub const SECRETS: [&str; 12] = ["chatgptLogin", "spotifyRefreshToken", "soundcloudRefreshToken", "spotifyClientSecret", "soundcloudClientSecret", "anthropicApiKey", "openaiApiKey", "geminiApiKey", "mistralApiKey", "customApiKey", "omlxApiKey", "openrouterApiKey"];

/// The keychain name of each AI provider's key.
pub fn ai_secret(provider: &str) -> Option<&'static str> {
    match provider {
        "claude" | "" => Some("anthropicApiKey"),
        "openai" => Some("openaiApiKey"),
        "gemini" => Some("geminiApiKey"),
        "mistral" => Some("mistralApiKey"),
        "openrouter" => Some("openrouterApiKey"),
        "custom" => Some("customApiKey"),
        "omlx" => Some("omlxApiKey"),
        _ => None,
    }
}

fn entry(name: &str) -> Result<keyring::Entry, String> {
    keyring::Entry::new("app.deckprep.desktop", name).map_err(|e| e.to_string())
}

// Reading a key from the macOS keychain can ask for the login password, so keys are read only
// when they are used, and at most once per launch. Which keys are saved is kept in a small list
// next to the settings (names only, never values), so showing Settings never touches the keychain.
static CACHE: std::sync::Mutex<Option<std::collections::HashMap<String, String>>> = std::sync::Mutex::new(None);

fn index_path() -> PathBuf {
    path().with_file_name("saved-keys.json")
}

/// Names of the keys saved in the keychain.
pub fn saved_secrets() -> Vec<String> {
    if let Some(list) = std::fs::read(index_path()).ok().and_then(|b| serde_json::from_slice::<Vec<String>>(&b).ok()) {
        return list.into_iter().filter(|n| SECRETS.contains(&n.as_str())).collect();
    }
    // Saved before this list existed: check once, then remember.
    let list: Vec<String> = SECRETS.iter().filter(|n| !secret(n).is_empty()).map(|n| n.to_string()).collect();
    write_index(&list);
    list
}

fn write_index(list: &[String]) {
    let p = index_path();
    let _ = std::fs::create_dir_all(p.parent().unwrap());
    let _ = std::fs::write(p, serde_json::to_vec(list).unwrap());
}

pub fn secret(name: &str) -> String {
    let mut cache = CACHE.lock().unwrap();
    let map = cache.get_or_insert_with(Default::default);
    if let Some(v) = map.get(name) {
        return v.clone();
    }
    let v = entry(name).and_then(|e| e.get_password().map_err(|e| e.to_string())).unwrap_or_default();
    map.insert(name.to_string(), v.clone());
    v
}

/// A key's value, or empty without asking the keychain when it isn't saved.
pub fn secret_if_saved(name: &str) -> String {
    if saved_secrets().iter().any(|n| n == name) { secret(name) } else { String::new() }
}

pub fn set_secret(name: &str, value: &str) -> Result<(), String> {
    if !SECRETS.contains(&name) {
        return Err("unknown secret".into());
    }
    let e = entry(name)?;
    if value.is_empty() {
        match e.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => {}
            Err(err) => return Err(err.to_string()),
        }
    } else {
        e.set_password(value).map_err(|e| e.to_string())?;
    }
    CACHE.lock().unwrap().get_or_insert_with(Default::default).insert(name.to_string(), value.to_string());
    let mut list: Vec<String> = saved_secrets().into_iter().filter(|n| n != name).collect();
    if !value.is_empty() {
        list.push(name.to_string());
    }
    write_index(&list);
    Ok(())
}

pub fn credentials(s: &Settings) -> deckprep_core::metadata::Credentials {
    deckprep_core::metadata::Credentials {
        spotify_client_id: s.spotify_client_id.clone(),
        spotify_client_secret: if s.spotify_client_id.is_empty() { String::new() } else { secret_if_saved("spotifyClientSecret") },
        soundcloud_client_id: s.soundcloud_client_id.clone(),
        soundcloud_client_secret: if s.soundcloud_client_id.is_empty() { String::new() } else { secret_if_saved("soundcloudClientSecret") },
        spotify_access_token: String::new(),
        soundcloud_access_token: String::new(),
    }
}
