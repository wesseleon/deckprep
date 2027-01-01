//! The desktop app: holds the open library and runs the engine for the UI.

use std::sync::atomic::{AtomicBool, Ordering};
#[cfg(target_os = "macos")]
mod native;
mod plan;
mod settings;
mod volumes;
mod watch;

use deckprep_core::model::{Playlist, Tags, TrackItem};
use deckprep_core::{ai, analyze, artwork, export, metadata, scan, session};
use rayon::prelude::*;
use serde::Serialize;
use settings::Settings;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use tauri::{AppHandle, Emitter, Manager, State};

#[derive(Default)]
pub(crate) struct Library {
    root: Option<PathBuf>,
    tracks: Vec<TrackItem>,
    playlists: Vec<Playlist>,
    /// Sets, gigs and smart crates for this library.
    planner: deckprep_core::planner::Planner,
    /// Unapplied work saved in an earlier run, waiting for the user to pick it
    /// up or let it go. Auto-save leaves the saved copy alone until then.
    pending: Option<session::Session>,
}

pub(crate) struct AppState {
    library: Mutex<Library>,
    settings: Mutex<Settings>,
    /// Apply is writing to the library's drive: the watcher ignores what it sees.
    applying: AtomicBool,
    watcher: Mutex<Option<watch::Watcher>>,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub(crate) struct LibraryView {
    root: Option<String>,
    name: String,
    has_export: bool,
    tracks: Vec<TrackItem>,
    playlists: Vec<Playlist>,
    /// Work from an earlier run that can be picked up.
    restorable: Option<Restorable>,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct Restorable {
    /// Unix seconds.
    saved_at: i64,
    tracks: usize,
    playlists: usize,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct ProgressEvent {
    task: String,
    done: usize,
    total: usize,
    current: String,
}

fn progress(app: &AppHandle, task: &str, done: usize, total: usize, current: &str) {
    let _ = app.emit("progress", ProgressEvent { task: task.into(), done, total, current: current.into() });
}

fn view(lib: &Library) -> LibraryView {
    let root = lib.root.as_ref();
    LibraryView {
        root: root.map(|r| r.to_string_lossy().to_string()),
        name: root
            .and_then(|r| r.file_name())
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| root.map(|r| r.to_string_lossy().to_string()).unwrap_or_default()),
        has_export: root.map(|r| r.join("PIONEER/rekordbox/export.pdb").exists()).unwrap_or(false),
        tracks: lib.tracks.clone(),
        playlists: lib.playlists.clone(),
        restorable: lib.pending.as_ref().map(|s| Restorable { saved_at: s.saved_at, tracks: s.tracks.len(), playlists: s.playlists.len() }),
    }
}

/// Saves the open library's unapplied work, when it changed since last time.
fn autosave(state: &AppState, last: &mut String) {
    // Apply rescans the library when it's done; a copy saved halfway would bring back edits it just wrote.
    if state.applying.load(Ordering::SeqCst) {
        return;
    }
    let (path, s) = {
        let lib = state.library.lock().unwrap();
        let Some(root) = lib.root.as_ref() else { return };
        if lib.pending.is_some() {
            return;
        }
        (session::file(&settings::cache_dir(), root), session::capture(root, &lib.tracks, &lib.playlists))
    };
    // Compare without the time stamp.
    let key = serde_json::to_string(&(&s.root, &s.tracks, &s.playlists)).unwrap_or_default();
    if key != *last && session::save(&path, &s).is_ok() {
        *last = key;
    }
}

/// Picks up the work saved in an earlier run.
#[tauri::command]
fn restore_session(state: State<AppState>) -> LibraryView {
    let mut lib = state.library.lock().unwrap();
    if let Some(s) = lib.pending.take() {
        let Library { tracks, playlists, .. } = &mut *lib;
        session::restore(&s, tracks, playlists);
    }
    view(&lib)
}

/// Lets the work saved in an earlier run go.
#[tauri::command]
fn discard_session(state: State<AppState>) -> LibraryView {
    let mut lib = state.library.lock().unwrap();
    if lib.pending.take().is_some() {
        if let Some(root) = &lib.root {
            session::remove(&session::file(&settings::cache_dir(), root));
        }
    }
    view(&lib)
}

/// Sends changed tracks to the UI.
fn emit_tracks(app: &AppHandle, tracks: Vec<TrackItem>) {
    if !tracks.is_empty() {
        let _ = app.emit("tracks-updated", tracks);
    }
}

fn with_track<R>(state: &AppState, id: &str, f: impl FnOnce(&mut TrackItem) -> R) -> Result<R, String> {
    let mut lib = state.library.lock().unwrap();
    let t = lib.tracks.iter_mut().find(|t| t.id == id).ok_or("That track isn't in the library any more")?;
    Ok(f(t))
}

// ---------- Settings ----------

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct SettingsView {
    settings: Settings,
    /// Which secrets are stored (never their values).
    secrets: Vec<String>,
    version: String,
    glass_supported: bool,
    /// Windows: Mica is behind the window, so it can be see-through.
    mica: bool,
    /// This build can sign in to SoundCloud (its helper is set up).
    soundcloud_sign_in: bool,
}

/// Tells every window, and the native Settings window on macOS, that settings changed.
/// The Appearance setting for the native parts too (window material, toolbar, inspector,
/// Settings), not only the web view: "system" follows macOS, else light or dark.
fn apply_theme(app: &AppHandle) {
    let theme = match app.state::<AppState>().settings.lock().unwrap().theme.as_str() {
        "light" => Some(tauri::Theme::Light),
        "dark" => Some(tauri::Theme::Dark),
        _ => None,
    };
    app.set_theme(theme);
    #[cfg(target_os = "macos")]
    {
        let accent = app.state::<AppState>().settings.lock().unwrap().accent.clone();
        let _ = app.run_on_main_thread(move || native::set_accent(&accent));
    }
}

fn settings_changed(app: &AppHandle) {
    apply_theme(app);
    let v = settings_view(app);
    let _ = app.emit("settings-changed", v.clone());
    #[cfg(target_os = "macos")]
    {
        let json = native_view(app, &v);
        let _ = app.run_on_main_thread(move || native::settings_update(&json));
    }
}

#[cfg(target_os = "macos")]
fn native_view(app: &AppHandle, v: &SettingsView) -> serde_json::Value {
    let mut json = serde_json::to_value(v).unwrap_or_default();
    json["cacheSize"] = cache_size().into();
    let _ = app;
    json
}

fn settings_view(app: &AppHandle) -> SettingsView {
    let s = app.state::<AppState>().settings.lock().unwrap().clone();
    let secrets = settings::saved_secrets();
    SettingsView { settings: s, secrets, version: app.package_info().version.to_string(), glass_supported: GLASS_SUPPORTED.load(Ordering::Relaxed), mica: MICA.load(Ordering::Relaxed), soundcloud_sign_in: deckprep_core::connect::soundcloud_ready() }
}

/// Whether this Mac has Liquid Glass (macOS 26 and newer).
static GLASS_SUPPORTED: AtomicBool = AtomicBool::new(false);
/// Whether Mica could be put behind the window (Windows 11).
static MICA: AtomicBool = AtomicBool::new(false);

/// The main window's backdrop: Liquid Glass, or the classic sidebar material.
fn apply_material(window: &tauri::WebviewWindow, glass: bool) {
    #[cfg(target_os = "macos")]
    {
        use window_vibrancy::*;
        let _ = clear_liquid_glass(window);
        let _ = clear_vibrancy(window);
        // Liquid Glass is there on macOS 26+; the toggle needs it.
        if apply_liquid_glass(window, LiquidGlassOptions::new(NSGlassEffectViewStyle::Regular)).is_ok() {
            GLASS_SUPPORTED.store(true, Ordering::Relaxed);
            let _ = clear_liquid_glass(window);
        }
        // As in Finder: the sidebar material behind the window (the content column paints itself solid),
        // so the desktop shows through the sidebar. Off means a solid window.
        if glass {
            let _ = apply_vibrancy(window, NSVisualEffectMaterial::Sidebar, Some(NSVisualEffectState::FollowsWindowActiveState), None);
        }
    }
    #[cfg(target_os = "windows")]
    MICA.store(window_vibrancy::apply_mica(window, None).is_ok(), Ordering::Relaxed);
    #[cfg(target_os = "linux")]
    let _ = (window, glass);
}

#[tauri::command]
fn get_settings(app: AppHandle) -> SettingsView {
    settings_view(&app)
}

/// Saves settings from the Settings window and tells every window: the main
/// window shows the new theme and which files the output format converts.
#[tauri::command]
fn save_settings(app: AppHandle, settings: Settings) -> Result<LibraryView, String> {
    settings::save(&settings)?;
    let state = app.state::<AppState>();
    let output = settings.output;
    let glass_changed = state.settings.lock().unwrap().glass != settings.glass;
    if glass_changed {
        for (_, w) in app.webview_windows() {
            let glass = settings.glass;
            let w2 = w.clone();
            let _ = w.run_on_main_thread(move || apply_material(&w2, glass));
        }
    }
    *state.settings.lock().unwrap() = settings;
    let v = {
        let mut lib = state.library.lock().unwrap();
        export::mark_conversions(&mut lib.tracks, &output);
        view(&lib)
    };
    settings_changed(&app);
    if v.root.is_some() {
        let _ = app.emit("library-changed", v.clone());
    }
    Ok(v)
}

#[tauri::command]
fn set_secret(app: AppHandle, name: String, value: String) -> Result<(), String> {
    settings::set_secret(&name, &value)?;
    settings_changed(&app);
    Ok(())
}

/// One-click Spotify: sign in in the browser, and keep the refresh token in the keychain.
#[tauri::command]
async fn connect_spotify(app: AppHandle) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    let opener = app.clone();
    let refresh = deckprep_core::connect::spotify(move |url| opener.opener().open_url(url, None::<&str>).map_err(|e| e.to_string())).await?;
    settings::set_secret("spotifyRefreshToken", &refresh)?;
    settings_changed(&app);
    Ok(())
}

/// One-click SoundCloud: sign in in the browser, through Deckprep's helper for the secret.
#[tauri::command]
async fn connect_soundcloud(app: AppHandle) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    let opener = app.clone();
    let refresh = deckprep_core::connect::soundcloud(move |url| opener.opener().open_url(url, None::<&str>).map_err(|e| e.to_string())).await?;
    settings::set_secret("soundcloudRefreshToken", &refresh)?;
    settings_changed(&app);
    Ok(())
}

/// One-click AI: OpenRouter's sign-in in the browser, or a model server already running
/// on this computer. Saves the key in the keychain and picks the provider.
#[tauri::command]
async fn connect_ai(app: AppHandle, provider: String) -> Result<String, String> {
    use tauri_plugin_opener::OpenerExt;
    let (id, model, url) = match provider.as_str() {
        "openrouter" => {
            let opener = app.clone();
            let key = deckprep_core::connect::openrouter(move |url| opener.opener().open_url(url, None::<&str>).map_err(|e| e.to_string())).await?;
            settings::set_secret("openrouterApiKey", &key)?;
            ("openrouter", "openrouter/auto".to_string(), String::new())
        }
        "chatgpt" => {
            let opener = app.clone();
            let login = deckprep_core::connect::chatgpt(move |url| opener.opener().open_url(url, None::<&str>).map_err(|e| e.to_string()), chatgpt_login()).await?;
            let (access, login) = deckprep_core::connect::chatgpt_access(&login).await?;
            settings::set_secret("chatgptLogin", &serde_json::to_string(&login).map_err(|e| e.to_string())?)?;
            // The first model the account lists, unless the one set is among them.
            let models = deckprep_core::connect::chatgpt_models(&access).await.unwrap_or_default();
            let current = app.state::<AppState>().settings.lock().unwrap().ai_model.clone();
            let model = if models.contains(&current) { current } else { models.first().cloned().unwrap_or(current) };
            ("openai", model, String::new())
        }
        "local" => {
            let (id, model) = deckprep_core::connect::local_ai().await.ok_or("No model server is running on this computer. Start Ollama or LM Studio’s server and try again.")?;
            let url = if id == "ollama" { "http://localhost:11434/v1" } else { "http://localhost:1234/v1" };
            (id, model, url.to_string())
        }
        _ => return Err(format!("{provider} has no one-click sign-in.")),
    };
    {
        let state = app.state::<AppState>();
        let mut s = state.settings.lock().unwrap();
        s.ai_provider = id.into();
        s.ai_model = model;
        s.ai_base_url = url;
        settings::save(&s)?;
    }
    settings_changed(&app);
    Ok(id.into())
}

/// The provider, ready to call: signed in with ChatGPT, a fresh token on the user's plan
/// (the refresh token changes each time, so the new login is saved).
async fn ai_provider_now(app: &AppHandle) -> Result<ai::Provider, String> {
    let mut p = ai_provider(app);
    if p.kind == "openai" {
        if let Some(login) = chatgpt_login() {
            let (access, next) = deckprep_core::connect::chatgpt_access(&login).await?;
            settings::set_secret("chatgptLogin", &serde_json::to_string(&next).map_err(|e| e.to_string())?)?;
            p.kind = "chatgpt".into();
            p.api_key = access;
            p.base_url = deckprep_core::connect::CHATGPT_RESOURCE.into();
        }
    }
    Ok(p)
}

fn chatgpt_login() -> Option<deckprep_core::connect::ChatGptLogin> {
    Some(settings::secret_if_saved("chatgptLogin")).filter(|s| !s.is_empty()).and_then(|s| serde_json::from_str(&s).ok())
}

fn ai_provider(app: &AppHandle) -> ai::Provider {
    let s = app.state::<AppState>().settings.lock().unwrap().clone();
    let base_url = match s.ai_provider.as_str() {
        "openai" => "https://api.openai.com/v1".to_string(),
        "gemini" => "https://generativelanguage.googleapis.com/v1beta/openai".to_string(),
        "mistral" => "https://api.mistral.ai/v1".to_string(),
        "openrouter" => "https://openrouter.ai/api/v1".to_string(),
        _ => s.ai_base_url.clone(),
    };
    ai::Provider {
        api_key: settings::ai_secret(&s.ai_provider).map(settings::secret).unwrap_or_default(),
        kind: s.ai_provider,
        model: s.ai_model,
        base_url,
    }
}

/// Names files with the AI chosen in Settings, including the one built into the system.
async fn guess_names(p: &ai::Provider, items: &[ai::Item]) -> Result<Vec<ai::Guess>, String> {
    if p.kind == "apple" {
        #[cfg(target_os = "macos")]
        {
            let status = native::apple_ai_status();
            if !status.is_empty() {
                return Err(status);
            }
            // The on-device model has a small context: a few files at a time.
            let mut out = vec![];
            for (n, chunk) in items.chunks(8).enumerate() {
                let reply = native::apple_ai_ask(&ai::prompt_for(n * 8, chunk)).await?;
                out.extend(ai::parse_reply(&reply)?);
            }
            return Ok(out);
        }
        #[cfg(not(target_os = "macos"))]
        return Err("Apple Intelligence is only on macOS".into());
    }
    ai::guess(p, items).await
}

/// Checks the AI set up in Settings by naming one made-up file.
#[tauri::command]
async fn test_ai(app: AppHandle) -> Result<String, String> {
    let p = ai_provider_now(&app).await?;
    let item = ai::Item { file_name: "01_daft_punk-around_the_world_(radio_edit)_320.mp3".into(), folder: String::new(), artist: String::new(), title: String::new() };
    let g = guess_names(&p, &[item]).await?;
    let g = g.first().ok_or("No answer")?;
    Ok(format!("{} – {}{}", g.artist, g.title, if g.mix.is_empty() { String::new() } else { format!(" ({})", g.mix) }))
}

/// macOS: shows the first-run tour as a native sheet. Elsewhere the web view draws it.
#[tauri::command]
fn show_tour(app: AppHandle) -> Result<bool, String> {
    #[cfg(target_os = "macos")]
    {
        let json = native_view(&app, &settings_view(&app));
        app.run_on_main_thread(move || native::tour_show(&json)).map_err(|e| e.to_string())?;
        return Ok(true);
    }
    #[allow(unreachable_code)]
    Ok(false)
}

/// Opens the Settings window (or brings it forward) at a pane.
#[tauri::command]
fn open_settings(app: AppHandle, pane: Option<String>) -> Result<(), String> {
    let pane = pane.unwrap_or_else(|| "general".into());
    #[cfg(target_os = "macos")]
    {
        let json = native_view(&app, &settings_view(&app));
        return app.run_on_main_thread(move || native::settings_show(&json, &pane)).map_err(|e| e.to_string());
    }
    #[allow(unreachable_code)]
    if let Some(w) = app.get_webview_window("settings") {
        let _ = app.emit_to("settings", "settings-pane", pane);
        let _ = w.unminimize();
        return w.set_focus().map_err(|e| e.to_string());
    }
    let url = tauri::WebviewUrl::App(format!("index.html#settings/{pane}").into());
    let b = tauri::WebviewWindowBuilder::new(&app, "settings", url)
        .title("Settings")
        .inner_size(660.0, 520.0)
        .min_inner_size(560.0, 320.0)
        .resizable(false)
        .minimizable(false)
        .maximizable(false)
        .center();
    // macOS: the toolbar of panes sits in the title bar, as in system apps.
    #[cfg(target_os = "macos")]
    let b = b.title_bar_style(tauri::TitleBarStyle::Overlay).hidden_title(true).transparent(true);
    #[cfg(target_os = "windows")]
    let b = b.transparent(true);
    let w = b.build().map_err(|e| e.to_string())?;
    let glass = app.state::<AppState>().settings.lock().unwrap().glass;
    apply_material(&w, glass);
    Ok(())
}

/// System icons for the web view: SF Symbols on macOS, the icon theme's symbolic icons on Linux.
/// Windows uses the Segoe Fluent Icons font instead, so it gets nothing here.
#[tauri::command]
fn system_icons(names: Vec<String>, points: f64, weight: i32) -> std::collections::HashMap<String, String> {
    #[cfg(target_os = "macos")]
    return native::symbols(&names, points, weight);
    #[cfg(target_os = "linux")]
    return volumes::theme_icons(&names);
    #[allow(unreachable_code)]
    {
        let _ = (names, points, weight);
        Default::default()
    }
}

/// The main window's native toolbar (macOS): what it shows and whether its buttons work.
#[tauri::command]
fn native_toolbar(app: AppHandle, state: serde_json::Value) {
    #[cfg(target_os = "macos")]
    let _ = app.run_on_main_thread(move || native::toolbar_update(&state));
    #[cfg(not(target_os = "macos"))]
    let _ = (app, state);
}

/// The About panel (macOS): AppKit's, with the credit line carrying the LEEEON mark.
#[tauri::command]
fn show_about(app: AppHandle, view: serde_json::Value) {
    #[cfg(target_os = "macos")]
    let _ = app.run_on_main_thread(move || native::about_show(&view));
    #[cfg(not(target_os = "macos"))]
    let _ = (app, view);
}

/// The Import sheet (macOS): a real AppKit sheet, so it has Liquid Glass. The web view keeps
/// the state and sends it whole; the sheet answers with "import" events.
/// macOS: the Apply sheet's view (Apply.swift), or { open: false }.
#[tauri::command]
fn native_apply(app: AppHandle, state: serde_json::Value) {
    #[cfg(target_os = "macos")]
    let _ = app.run_on_main_thread(move || native::apply_update(&state));
    #[cfg(not(target_os = "macos"))]
    let _ = (app, state);
}

#[tauri::command]
fn native_import(app: AppHandle, state: serde_json::Value) {
    #[cfg(target_os = "macos")]
    let _ = app.run_on_main_thread(move || native::import_update(&state));
    #[cfg(not(target_os = "macos"))]
    let _ = (app, state);
}

/// The native track inspector (macOS): what it shows and where the web view's column for it is.
#[tauri::command]
fn native_inspector(app: AppHandle, view: serde_json::Value) {
    #[cfg(target_os = "macos")]
    let _ = app.run_on_main_thread(move || native::inspector_update(&view));
    #[cfg(not(target_os = "macos"))]
    let _ = (app, view);
}

/// What the native Settings window and toolbar ask for.
#[cfg(target_os = "macos")]
fn on_native(app: &AppHandle, kind: &str, v: serde_json::Value) {
    match kind {
        "settings" => {
            if let Ok(s) = serde_json::from_value::<Settings>(v) {
                let _ = save_settings(app.clone(), s);
            }
        }
        "secret" => {
            let name = v["name"].as_str().unwrap_or_default().to_string();
            let value = v["value"].as_str().unwrap_or_default().to_string();
            let _ = set_secret(app.clone(), name, value);
        }
        "toolbar" | "chrome" | "inspector" | "import" | "apply" => {
            let _ = app.emit_to("main", kind, v);
        }
        "action" => match v["id"].as_str().unwrap_or_default() {
            "forgetSecrets" => {
                let _ = forget_secrets(app.clone());
            }
            "clearCache" => {
                let _ = clear_cache();
                settings_changed(app);
            }
            "tourDone" => {
                let _ = app.emit_to("main", "tour-done", ());
            }
            "checkUpdates" => {
                let _ = app.emit_to("main", "check-updates", ());
            }
            "privacyHelp" => {
                let _ = open_help(app.clone(), Some("privacy".into()));
            }
            action @ ("connectSpotify" | "connectSoundCloud") => {
                let app = app.clone();
                let soundcloud = action == "connectSoundCloud";
                tauri::async_runtime::spawn(async move {
                    use tauri_plugin_dialog::{DialogExt, MessageDialogKind};
                    let done = if soundcloud { connect_soundcloud(app.clone()).await } else { connect_spotify(app.clone()).await };
                    let (kind, title, text) = match done {
                        Ok(()) => (
                            MessageDialogKind::Info,
                            if soundcloud { "Connected to SoundCloud" } else { "Connected to Spotify" },
                            "Playlist links now import through your account, private ones too.".to_string(),
                        ),
                        Err(e) => (MessageDialogKind::Error, "Not connected", e),
                    };
                    app.dialog().message(text).title(title).kind(kind).show(|_| {});
                });
            }
            action @ ("connectOpenRouter" | "findLocalAi" | "connectChatGpt") => {
                let app = app.clone();
                let which = match action { "connectOpenRouter" => "openrouter", "connectChatGpt" => "chatgpt", _ => "local" };
                tauri::async_runtime::spawn(async move {
                    use tauri_plugin_dialog::{DialogExt, MessageDialogKind};
                    match connect_ai(app.clone(), which.into()).await {
                        // OpenAI asks apps to say once that the user's plan pays.
                        Ok(p) if p == "openai" => {
                            use tauri_plugin_dialog::MessageDialogButtons;
                            app.dialog()
                                .message("Fix Names now runs on your ChatGPT plan and counts toward its usage limits. You can set a limit for Deckprep at chatgpt.com/settings/usage.")
                                .title("You’re using your ChatGPT plan")
                                .kind(MessageDialogKind::Info)
                                .buttons(MessageDialogButtons::OkCustom("Got it".into()))
                                .show(|_| {});
                        }
                        Ok(p) => {
                            let name = match p.as_str() { "openrouter" => "OpenRouter", "ollama" => "Ollama", _ => "LM Studio" };
                            app.dialog().message(format!("Fix Names now uses {name}.")).title(format!("Connected to {name}")).kind(MessageDialogKind::Info).show(|_| {});
                        }
                        Err(e) => {
                            app.dialog().message(e).title("Not connected").kind(MessageDialogKind::Error).show(|_| {});
                        }
                    }
                });
            }
            "soundcloudLookup" => {
                let app = app.clone();
                tauri::async_runtime::spawn(async move {
                    use tauri_plugin_dialog::{DialogExt, MessageDialogKind};
                    let (kind, title, text) = match soundcloud_profile_lookup(app.clone()).await {
                        Ok(r) => {
                            let plural = |n: usize, one: &str| format!("{n} {one}{}", if n == 1 { "" } else { "s" });
                            let line = format!("{}, {}: {} matched.", plural(r.sets, "set"), plural(r.songs, "song"), plural(r.matched, "file"));
                            let more = if r.note.is_empty() { " Covers and details are ready to review.".to_string() } else { format!(" {}", r.note) };
                            (MessageDialogKind::Info, format!("Looked up {}", r.name), line + &more)
                        }
                        Err(e) => (MessageDialogKind::Error, "Couldn’t look up SoundCloud".to_string(), e),
                    };
                    app.dialog().message(text).title(title).kind(kind).show(|_| {});
                });
            }
            "testAi" => {
                let app = app.clone();
                tauri::async_runtime::spawn(async move {
                    use tauri_plugin_dialog::{DialogExt, MessageDialogKind};
                    let (kind, title, text) = match test_ai(app.clone()).await {
                        Ok(names) => (MessageDialogKind::Info, "The AI is connected", format!("It named a test file: {names}")),
                        Err(e) => (MessageDialogKind::Error, "The AI didn’t answer", e),
                    };
                    app.dialog().message(text).title(title).kind(kind).show(|_| {});
                });
            }
            _ => {}
        },
        _ => {}
    }
}

fn ensure_online(app: &AppHandle) -> Result<(), String> {
    if app.state::<AppState>().settings.lock().unwrap().online {
        Ok(())
    } else {
        Err("Online lookups are off. Turn them on in Settings → Privacy.".into())
    }
}

/// Privacy: forget every saved key and password.
#[tauri::command]
fn forget_secrets(app: AppHandle) -> Result<(), String> {
    for n in settings::SECRETS {
        settings::set_secret(n, "")?;
    }
    settings_changed(&app);
    Ok(())
}

/// Privacy: empty the cover and lookup cache. Returns the bytes freed.
#[tauri::command]
fn clear_cache() -> Result<u64, String> {
    let dir = settings::cache_dir();
    let size = dir_size(&dir);
    if dir.exists() {
        std::fs::remove_dir_all(&dir).map_err(|e| e.to_string())?;
    }
    Ok(size)
}

#[tauri::command]
fn cache_size() -> u64 {
    dir_size(&settings::cache_dir())
}

fn dir_size(p: &std::path::Path) -> u64 {
    std::fs::read_dir(p)
        .map(|rd| rd.flatten().map(|e| match e.metadata() {
            Ok(m) if m.is_dir() => dir_size(&e.path()),
            Ok(m) => m.len(),
            Err(_) => 0,
        }).sum())
        .unwrap_or(0)
}

/// Opens the Help window at a topic.
#[tauri::command]
fn open_help(app: AppHandle, topic: Option<String>) -> Result<(), String> {
    let topic = topic.unwrap_or_else(|| "start".into());
    if let Some(w) = app.get_webview_window("help") {
        let _ = app.emit_to("help", "help-topic", topic);
        let _ = w.unminimize();
        return w.set_focus().map_err(|e| e.to_string());
    }
    let url = tauri::WebviewUrl::App(format!("index.html#help/{topic}").into());
    let b = tauri::WebviewWindowBuilder::new(&app, "help", url)
        .title("Deckprep Help")
        .inner_size(820.0, 600.0)
        .min_inner_size(640.0, 420.0)
        .center();
    #[cfg(target_os = "macos")]
    let b = b.title_bar_style(tauri::TitleBarStyle::Overlay).hidden_title(true).traffic_light_position(tauri::LogicalPosition::new(18.0, 27.0)).transparent(true);
    #[cfg(target_os = "windows")]
    let b = b.transparent(true);
    let w = b.build().map_err(|e| e.to_string())?;
    let glass = app.state::<AppState>().settings.lock().unwrap().glass;
    apply_material(&w, glass);
    Ok(())
}

#[tauri::command]
fn list_volumes() -> Vec<volumes::Volume> {
    volumes::list()
}

// ---------- Library ----------

/// Scans the open library again (the watcher's way in).
pub(crate) async fn reopen(app: AppHandle, path: String) -> Result<LibraryView, String> {
    open_library(app, path).await
}

#[tauri::command]
async fn open_library(app: AppHandle, path: String) -> Result<LibraryView, String> {
    let root = PathBuf::from(&path);
    let cache = settings::cache_dir();
    let app2 = app.clone();
    let scan = tauri::async_runtime::spawn_blocking(move || scan::scan(&root, &cache, &|d, t| progress(&app2, "scan", d, t, "")))
        .await
        .map_err(|e| e.to_string())??;
    // The player streams files through the asset protocol, whose fixed scope covers the home folder and
    // mounted drives; a library opened anywhere else (another disk's folder, /srv/music) is allowed too.
    if let Err(e) = app.asset_protocol_scope().allow_directory(&scan.root, true) {
        eprintln!("asset scope: {e}");
    }
    let state = app.state::<AppState>();
    {
        let mut s = state.settings.lock().unwrap();
        s.recent.retain(|r| r != &path);
        s.recent.insert(0, path.clone());
        s.recent.truncate(8);
        let _ = settings::save(&s);
    }
    let mut lib = state.library.lock().unwrap();
    // Another library was open: keep its unapplied work as it is right now.
    if let Some(old) = lib.root.as_ref().filter(|r| **r != scan.root) {
        if lib.pending.is_none() {
            let _ = session::save(&session::file(&settings::cache_dir(), old), &session::capture(old, &lib.tracks, &lib.playlists));
        }
    }
    // The stick's own playlists, for the sidebar.
    let mut playlists: Vec<Playlist> = vec![];
    if let Some(e) = &scan.existing {
        let path_of: std::collections::HashMap<u32, String> = scan.tracks.iter().filter_map(|t| t.pdb_id.map(|i| (i, t.id.clone()))).collect();
        for n in e.nodes.iter().filter(|n| !n.is_folder) {
            let ids = e
                .entries
                .iter()
                .find(|(p, _)| *p == n.id)
                .map(|(_, ts)| ts.iter().filter_map(|t| path_of.get(t).cloned()).collect())
                .unwrap_or_default();
            playlists.push(Playlist { id: format!("stick:{}", n.id), name: n.name.clone(), source: "stick".into(), url: None, track_ids: ids, missing: vec![] });
        }
    }
    // Playlists from a linked stick, waiting for the next Apply to be written here.
    for w in deckprep_core::sync::waiting(&scan.root) {
        playlists.retain(|p| p.name != w.name);
        playlists.push(w);
    }
    // Keep imported playlists when the same library is reopened.
    let same = lib.root.as_ref() == Some(&scan.root);
    if same {
        let kept: Vec<Playlist> = lib.playlists.iter().filter(|p| p.source != "stick").cloned().collect();
        // Once applied, an imported playlist or gig crate is also on the stick: show it once.
        playlists.retain(|s| !kept.iter().any(|k| k.name == s.name));
        playlists.extend(kept);
    }
    let mut tracks = scan.tracks;
    export::mark_conversions(&mut tracks, &state.settings.lock().unwrap().output);
    let planner = deckprep_core::planner::load_for(&settings::cache_dir(), &scan.root);
    // Unapplied work saved for this library. Reopened in this run (after Apply,
    // or when the drive changed): it goes straight back on. From an earlier
    // run: the user picks it up or lets it go.
    let saved = session::load(&session::file(&settings::cache_dir(), &scan.root));
    let mut pending = None;
    match saved {
        Some(s) if same && lib.pending.is_none() => {
            session::restore(&s, &mut tracks, &mut playlists);
        }
        Some(s) => pending = Some(s),
        None => {}
    }
    let root = scan.root.clone();
    *lib = Library { root: Some(scan.root), tracks, playlists, planner, pending };
    let v = view(&lib);
    drop(lib);
    *state.watcher.lock().unwrap() = watch::start(&app, &root);
    Ok(v)
}

/// Async, so a big library is copied and serialized off the main thread.
#[tauri::command]
async fn get_library(app: AppHandle) -> Result<LibraryView, String> {
    Ok(view(&app.state::<AppState>().library.lock().unwrap()))
}

#[tauri::command]
fn update_track(state: State<AppState>, id: String, proposed: Tags, skip: bool) -> Result<TrackItem, String> {
    with_track(&state, &id, |t| {
        t.proposed = proposed;
        t.skip = skip;
        t.clone()
    })
}

/// Sets one field on several tracks at once (genre for a whole folder, say).
#[tauri::command]
fn update_tracks(state: State<AppState>, ids: Vec<String>, field: String, value: serde_json::Value) -> Result<Vec<TrackItem>, String> {
    let mut lib = state.library.lock().unwrap();
    let mut out = vec![];
    for t in lib.tracks.iter_mut().filter(|t| ids.contains(&t.id)) {
        if field == "skip" {
            t.skip = value.as_bool().unwrap_or(false);
        } else if field == "favorite" {
            t.favorite = value.as_bool().unwrap_or(false);
        } else if field == "sample" {
            t.sample = value.as_bool().unwrap_or(false);
        } else {
            let mut v = serde_json::to_value(&t.proposed).unwrap();
            v[field.as_str()] = value.clone();
            t.proposed = serde_json::from_value(v).map_err(|e| e.to_string())?;
        }
        out.push(t.clone());
    }
    Ok(out)
}

/// Suggests hot cues A–H (intro, drops, breakdowns, outro) from the beat grid and
/// waveform; memory cues stay. Uses the stick's analysis, else Deckprep's own.
#[tauri::command]
async fn suggest_cues(app: AppHandle, id: String) -> Result<TrackItem, String> {
    tauri::async_runtime::spawn_blocking(move || suggest_cues_now(&app.state::<AppState>(), &id)).await.map_err(|e| e.to_string())?
}

fn suggest_cues_now(state: &AppState, id: &str) -> Result<TrackItem, String> {
    let suggested = cues_for(state, id)?;
    with_track(state, id, |t| {
        t.cues.retain(|c| c.slot == 0);
        t.cues.extend(suggested);
        t.cues.sort_by_key(|c| (c.slot == 0, c.slot, c.ms));
        t.clone()
    })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct CueBatch {
    tracks: Vec<TrackItem>,
    /// Tracks left as they were, with the reason.
    skipped: Vec<(String, String)>,
}

/// Hot cues for many tracks at once. `replace`: also for tracks that have hot
/// cues already (else those keep theirs). Memory cues always stay.
#[tauri::command]
async fn suggest_cues_many(app: AppHandle, ids: Vec<String>, replace: bool) -> Result<CueBatch, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let total = ids.len();
        let mut batch = CueBatch { tracks: vec![], skipped: vec![] };
        for (i, id) in ids.iter().enumerate() {
            progress(&app, "cues", i, total, id);
            let has_hot = with_track(&state, id, |t| t.cues.iter().any(|c| c.slot > 0)).unwrap_or(false);
            if has_hot && !replace {
                batch.skipped.push((id.clone(), "Has hot cues already".into()));
                continue;
            }
            match cues_for(&state, id) {
                Ok(suggested) => {
                    if let Ok(t) = with_track(&state, id, |t| {
                        t.cues.retain(|c| c.slot == 0);
                        t.cues.extend(suggested);
                        t.cues.sort_by_key(|c| (c.slot == 0, c.slot, c.ms));
                        t.clone()
                    }) {
                        batch.tracks.push(t);
                    }
                }
                Err(e) => batch.skipped.push((id.clone(), e)),
            }
        }
        progress(&app, "cues", total, total, "");
        emit_tracks(&app, batch.tracks.clone());
        Ok(batch)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Moves tracks' files to the Trash (the Recycle Bin on Windows) and takes them
/// out of the library. The UI asks first.
#[tauri::command]
async fn trash_tracks(app: AppHandle, ids: Vec<String>) -> Result<LibraryView, String> {
    // Off the main thread: moving many files can take a while.
    tauri::async_runtime::spawn_blocking(move || trash_now(&app.state::<AppState>(), &ids)).await.map_err(|e| e.to_string())?
}

fn trash_now(state: &AppState, ids: &[String]) -> Result<LibraryView, String> {
    let paths: Vec<(String, PathBuf)> = {
        let lib = state.library.lock().unwrap();
        lib.tracks.iter().filter(|t| ids.contains(&t.id)).map(|t| (t.id.clone(), PathBuf::from(&t.path))).collect()
    };
    let mut gone = vec![];
    let mut errors = vec![];
    for (id, p) in paths {
        match trash::delete(&p) {
            Ok(()) => gone.push(id),
            Err(e) => errors.push(format!("{}: {e}", p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default())),
        }
    }
    let mut lib = state.library.lock().unwrap();
    lib.tracks.retain(|t| !gone.contains(&t.id));
    for pl in lib.playlists.iter_mut() {
        pl.track_ids.retain(|i| !gone.contains(i));
    }
    if errors.is_empty() { Ok(view(&lib)) } else { Err(format!("Couldn't move to the Trash: {}", errors.join("; "))) }
}

/// Suggested hot cues for one track, from the stick's analysis or Deckprep's own.
fn cues_for(state: &AppState, id: &str) -> Result<Vec<deckprep_core::model::CuePoint>, String> {
    let (t, root) = {
        let lib = state.library.lock().unwrap();
        let t = lib.tracks.iter().find(|t| t.id == id).cloned().ok_or("That track isn't in the library any more")?;
        (t, lib.root.clone())
    };
    let stick = root.filter(|_| !t.analyze_path.is_empty()).map(|r| r.join(t.analyze_path.trim_start_matches('/')));
    let dat = stick.as_ref().and_then(|p| std::fs::read(p).ok());
    let ext = stick.as_ref().and_then(|p| std::fs::read(p.with_extension("EXT")).ok());
    let mut beats = dat.as_deref().map(cdj_export::anlz::read_beats).unwrap_or_default();
    let mut detail = match (&dat, &ext) {
        (Some(d), Some(e)) => cdj_export::wave::from_files(d, e).map(|w| w.detail).unwrap_or_default(),
        _ => vec![],
    };
    if let Some(a) = &t.analysis {
        if beats.is_empty() {
            let bpm = t.proposed.bpm.filter(|b| *b > 0.0).unwrap_or(a.bpm);
            beats = cdj_export::anlz::grid(bpm, a.grid_start, if a.duration > 0.0 { a.duration } else { t.info.duration });
        }
        if detail.is_empty() {
            let path = std::path::Path::new(&t.path);
            detail = analyze::load_waves(&analyze::waves_cache_path(&settings::cache_dir(), path)).map(|w| w.detail).unwrap_or_default();
        }
    }
    if beats.is_empty() || detail.is_empty() {
        return Err("Analyze the track first, so its beat grid and waveform are known.".into());
    }
    let suggested = deckprep_core::cues::suggest(&beats, &detail);
    if suggested.is_empty() {
        return Err("This track is too short to find its sections.".into());
    }
    Ok(suggested)
}

/// The 3-band waveform for drawing: 400 columns of low, mid, high (0–255), base64.
/// From the stick's own analysis (the CDJ-3000's), else Deckprep's. Empty when neither has one.
#[tauri::command]
async fn get_waveform(app: AppHandle, id: String) -> Result<String, String> {
    // Off the main thread, which draws the window: this reads files, maybe from a USB stick.
    tauri::async_runtime::spawn_blocking(move || get_waveform_now(&app.state::<AppState>(), id)).await.map_err(|e| e.to_string())
}

fn get_waveform_now(state: &AppState, id: String) -> String {
    use base64::Engine;
    let (t, root) = {
        let lib = state.library.lock().unwrap();
        match lib.tracks.iter().find(|t| t.id == id) {
            Some(t) => (t.clone(), lib.root.clone()),
            None => return String::new(),
        }
    };
    let stick = root.filter(|_| !t.analyze_path.is_empty()).map(|r| r.join(t.analyze_path.trim_start_matches('/')).with_extension("2EX"));
    let bands = stick
        .and_then(|p| std::fs::read(p).ok())
        .and_then(|b| cdj_export::wave::bands_from_2ex(&b))
        .filter(|b| !b.is_empty())
        .or_else(|| analyze::load_waves(&analyze::waves_cache_path(&settings::cache_dir(), std::path::Path::new(&t.path))).map(|w| w.bands))
        .unwrap_or_default();
    base64::engine::general_purpose::STANDARD.encode(cdj_export::wave::overview(&bands, 400))
}

/// Replaces a track's cues (the inspector's hot cues, memory cues kept).
#[tauri::command]
fn set_cues(state: State<AppState>, id: String, cues: Vec<deckprep_core::model::CuePoint>) -> Result<TrackItem, String> {
    with_track(&state, &id, |t| {
        t.cues = cues;
        t.cues.sort_by_key(|c| (c.slot == 0, c.slot, c.ms));
        t.clone()
    })
}

#[tauri::command]
fn revert_track(state: State<AppState>, id: String) -> Result<TrackItem, String> {
    with_track(&state, &id, |t| {
        t.proposed = t.current.clone();
        t.proposed_art = None;
        t.cues = t.current_cues.clone();
        t.favorite = t.current_favorite;
        t.clone()
    })
}

#[tauri::command]
async fn analyze_tracks(app: AppHandle, ids: Vec<String>) -> Result<(), String> {
    let state = app.state::<AppState>();
    let opts = state.settings.lock().unwrap().analysis_options();
    let work: Vec<(String, String)> =
        state.library.lock().unwrap().tracks.iter().filter(|t| ids.contains(&t.id)).map(|t| (t.id.clone(), t.path.clone())).collect();
    let cache = settings::cache_dir();
    let app2 = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let total = work.len();
        let done = std::sync::atomic::AtomicUsize::new(0);
        work.par_iter().for_each(|(id, path)| {
            let result = analyze::analyze(std::path::Path::new(path), &cache, opts);
            let n = done.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
            let state = app2.state::<AppState>();
            let updated = with_track(&state, id, |t| {
                match result {
                    Ok(a) => {
                        // Tempo and key from the analysis, unless the user or the stick set them.
                        if t.proposed.bpm.is_none() {
                            t.proposed.bpm = Some(a.bpm).filter(|b| *b > 0.0);
                        }
                        if t.proposed.key.is_empty() && !a.key.is_empty() {
                            t.proposed.key = a.key.clone();
                        }
                        t.analysis = Some(a);
                        t.error = None;
                    }
                    Err(e) => t.error = Some(e),
                }
                t.clone()
            });
            if let Ok(t) = updated {
                progress(&app2, "analyze", n, total, &t.file_name);
                emit_tracks(&app2, vec![t]);
            }
        });
    })
    .await
    .map_err(|e| e.to_string())
}

/// Looks tracks up online. Matches at least `autoApplyScore` sure are
/// applied right away; the rest wait for the user to pick one.
#[tauri::command]
async fn lookup_tracks(app: AppHandle, ids: Vec<String>) -> Result<(), String> {
    ensure_online(&app)?;
    let state = app.state::<AppState>();
    let threshold = state.settings.lock().unwrap().auto_apply_score;
    let work: Vec<TrackItem> = state.library.lock().unwrap().tracks.iter().filter(|t| ids.contains(&t.id)).cloned().collect();
    let client = metadata::client();
    // Signed in to Spotify, or an app of your own: Spotify is searched too.
    let spotify = {
        let creds = credentials_for(&app, "https://open.spotify.com/").await.unwrap_or_default();
        metadata::spotify_search_token(&client, &creds).await
    };
    let cache = settings::cache_dir();
    let total = work.len();
    // Deezer allows 50 requests per 5 s; three tracks at a time stays under it.
    let sem = std::sync::Arc::new(tokio::sync::Semaphore::new(3));
    let done = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let mut handles = vec![];
    for t in work {
        let (app, client, cache, sem, done, spotify) = (app.clone(), client.clone(), cache.clone(), sem.clone(), done.clone(), spotify.clone());
        handles.push(tauri::async_runtime::spawn(async move {
            let _permit = sem.acquire().await;
            let found = metadata::lookup_with(&client, &t, spotify.as_deref()).await;
            let best = found.as_ref().ok().and_then(|c| c.first().cloned()).filter(|c| c.score >= threshold);
            let art = match best.as_ref().and_then(|c| c.artwork_url.clone().map(|u| (u, c.source.clone()))) {
                Some((url, source)) => artwork::fetch(&client, &cache, &url, &source).await.ok(),
                None => None,
            };
            let state = app.state::<AppState>();
            let updated = with_track(&state, &t.id, |item| {
                match found {
                    Ok(c) => {
                        item.candidates = c;
                        if let Some(b) = &best {
                            metadata::apply_candidate(&mut item.proposed, b);
                            if art.is_some() {
                                item.proposed_art = art;
                            }
                        }
                    }
                    Err(e) => item.error = Some(format!("Lookup failed: {e}")),
                }
                item.clone()
            });
            let n = done.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
            if let Ok(t) = updated {
                progress(&app, "lookup", n, total, &t.file_name);
                emit_tracks(&app, vec![t]);
            }
        }));
    }
    for h in handles {
        let _ = h.await;
    }
    Ok(())
}

#[tauri::command]
async fn apply_candidate(app: AppHandle, id: String, index: usize, with_artwork: bool) -> Result<TrackItem, String> {
    let state = app.state::<AppState>();
    let cand = with_track(&state, &id, |t| t.candidates.get(index).cloned())?.ok_or("No such match")?;
    let client = metadata::client();
    // A Spotify or SoundCloud match with an ISRC: Deezer fills in the rest.
    let mut extra = None;
    if cand.source != "deezer" && !cand.tags.isrc.is_empty() {
        extra = metadata::deezer_by_isrc(&client, &cand.tags.isrc).await.ok();
    }
    let art_url = cand.artwork_url.clone().or_else(|| extra.as_ref().and_then(|e| e.artwork_url.clone()));
    let art = match (with_artwork, art_url) {
        (true, Some(url)) => artwork::fetch(&client, &settings::cache_dir(), &url, &cand.source).await.ok(),
        _ => None,
    };
    with_track(&state, &id, |t| {
        if let Some(e) = &extra {
            metadata::apply_candidate(&mut t.proposed, e);
        }
        metadata::apply_candidate(&mut t.proposed, &cand);
        if art.is_some() {
            t.proposed_art = art;
        }
        t.clone()
    })
}

/// A new cover from a file on disk or a picture link.
#[tauri::command]
async fn set_artwork(app: AppHandle, id: String, source: String) -> Result<TrackItem, String> {
    let cache = settings::cache_dir();
    let art = if source.starts_with("http://") || source.starts_with("https://") {
        artwork::fetch(&metadata::client(), &cache, &source, "manual").await?
    } else {
        let bytes = std::fs::read(&source).map_err(|e| e.to_string())?;
        artwork::store(&cache, &bytes, "manual")?
    };
    let state = app.state::<AppState>();
    with_track(&state, &id, |t| {
        t.proposed_art = Some(art);
        t.clone()
    })
}

/// A cover pasted from the clipboard: the image's bytes.
#[tauri::command]
fn set_artwork_data(app: AppHandle, id: String, bytes: Vec<u8>) -> Result<TrackItem, String> {
    if bytes.is_empty() {
        return Err("The clipboard has no image".into());
    }
    let art = artwork::store(&settings::cache_dir(), &bytes, "manual")?;
    let state = app.state::<AppState>();
    with_track(&state, &id, |t| {
        t.proposed_art = Some(art);
        t.clone()
    })
}

#[tauri::command]
fn clear_artwork(state: State<AppState>, id: String) -> Result<TrackItem, String> {
    with_track(&state, &id, |t| {
        t.proposed_art = None;
        t.clone()
    })
}

#[tauri::command]
async fn import_playlist(app: AppHandle, url: String) -> Result<Playlist, String> {
    // Not a link: a pasted tracklist. It only finds files and makes the playlist; with just
    // artist and title per line, it leaves the files' own details alone.
    if !url.trim_start().starts_with("http") {
        let remote = metadata::parse_tracklist(&url);
        if remote.is_empty() {
            return Err("No tracks found. Paste a playlist link, or lines such as “Artist - Title”.".into());
        }
        let state = app.state::<AppState>();
        let mut lib = state.library.lock().unwrap();
        let name = format!("Pasted playlist {}", lib.playlists.iter().filter(|p| p.source == "pasted").count() + 1);
        let id = format!("{}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0));
        let mut pl = metadata::match_playlist(&name, "pasted", &id, remote, &mut lib.tracks);
        pl.url = None;
        lib.playlists.push(pl.clone());
        return Ok(pl);
    }
    ensure_online(&app)?;
    let state = app.state::<AppState>();
    let creds = credentials_for(&app, &url).await?;
    let client = metadata::client();
    progress(&app, "playlist", 0, 1, "");
    let (name, remote) = metadata::import_playlist(&client, &url, &creds).await?;
    let source = if url.contains("soundcloud") { "soundcloud" } else if url.contains("deezer") { "deezer" } else { "spotify" };
    let playlist = {
        let mut lib = state.library.lock().unwrap();
        let pl = metadata::match_playlist(&name, source, &url, remote, &mut lib.tracks);
        lib.playlists.retain(|p| p.id != pl.id);
        lib.playlists.push(pl.clone());
        pl
    };
    // Each matched file takes the playlist's info and cover right away:
    // that is what the playlist was imported for.
    let total = playlist.track_ids.len();
    for (n, id) in playlist.track_ids.iter().enumerate() {
        if let Ok(t) = apply_candidate(app.clone(), id.clone(), 0, true).await {
            emit_tracks(&app, vec![t]);
        }
        progress(&app, "playlist", n + 1, total, "");
    }
    Ok(playlist)
}

/// The keys for a link, with fresh access tokens where the user signed in.
async fn credentials_for(app: &AppHandle, url: &str) -> Result<metadata::Credentials, String> {
    let state = app.state::<AppState>();
    let mut creds = settings::credentials(&state.settings.lock().unwrap());
    // Signed in to Spotify: a fresh token for this import (Spotify may hand out a new refresh token too).
    if url.contains("spotify.com") {
        if let Some(refresh) = Some(settings::secret_if_saved("spotifyRefreshToken")).filter(|r| !r.is_empty()) {
            let (access, next) = deckprep_core::connect::spotify_access(&refresh).await?;
            if let Some(next) = next {
                settings::set_secret("spotifyRefreshToken", &next)?;
            }
            creds.spotify_access_token = access;
        }
    }
    // Signed in to SoundCloud: the same, through Deckprep's helper.
    if url.contains("soundcloud.com") {
        if let Some(refresh) = Some(settings::secret_if_saved("soundcloudRefreshToken")).filter(|r| !r.is_empty()) {
            let (access, next) = deckprep_core::connect::soundcloud_access(&refresh).await?;
            if let Some(next) = next {
                settings::set_secret("soundcloudRefreshToken", &next)?;
            }
            creds.soundcloud_access_token = access;
        }
    }
    Ok(creds)
}

/// A SoundCloud track link for one file: its cover and details, applied like a chosen match.
#[tauri::command]
async fn lookup_soundcloud_track(app: AppHandle, id: String, url: String) -> Result<TrackItem, String> {
    let url = url.trim().to_string();
    if deckprep_core::soundcloud::canonical(&url).is_none() {
        return Err("Paste a SoundCloud track link".into());
    }
    ensure_online(&app)?;
    let creds = credentials_for(&app, &url).await?;
    let (_, found) = metadata::import_playlist(&metadata::client(), &url, &creds).await?;
    let [r] = <[_; 1]>::try_from(found).map_err(|_| "That’s a set. Paste a link to one track.".to_string())?;
    let state = app.state::<AppState>();
    with_track(&state, &id, |t| {
        let cand = deckprep_core::model::Candidate { source: "soundcloud".into(), tags: r.tags.clone(), duration: r.duration, artwork_url: r.artwork_url.clone(), score: 1.0, url: r.url.clone() };
        t.candidates.retain(|c| !(c.source == cand.source && c.url == cand.url));
        t.candidates.insert(0, cand);
    })?;
    apply_candidate(app.clone(), id, 0, true).await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SoundcloudSummary {
    name: String,
    /// Sets read, and how many of them the AI found.
    sets: usize,
    ai_sets: usize,
    /// Songs found on SoundCloud, and files that matched one.
    songs: usize,
    matched: usize,
    playlists: Vec<Playlist>,
    /// Why the AI couldn't help, if it couldn't.
    note: String,
}

/// Reads the profile saved in Settings → SoundCloud: its sets become playlists, and every
/// file that matches a song there takes its cover and details.
#[tauri::command]
async fn soundcloud_profile_lookup(app: AppHandle) -> Result<SoundcloudSummary, String> {
    use deckprep_core::soundcloud;
    let link = app.state::<AppState>().settings.lock().unwrap().soundcloud_profile.trim().to_string();
    if link.is_empty() {
        return Err("Add your SoundCloud profile link in Settings → SoundCloud first.".into());
    }
    ensure_online(&app)?;
    let client = metadata::client();
    progress(&app, "soundcloud", 0, 1, "");
    let mut profile = soundcloud::profile(&client, &link).await?;
    let known = profile.sets.len();
    // The pages list only some sets: the connected AI looks for the rest.
    let mut note = String::new();
    match ai_provider_now(&app).await {
        Ok(p) => match deckprep_core::ai::soundcloud_sets(&p, &profile.url, &profile.sets).await {
            Ok(found) => {
                let prefix = format!("{}/sets/", profile.url.trim_end_matches('/'));
                for s in found.iter().filter(|s| s.starts_with(&prefix)) {
                    soundcloud::add_set(&mut profile.sets, s);
                }
                if !deckprep_core::ai::can_search_web(&p) && profile.set_count as usize > known {
                    note = "Models on this computer can’t search the web for sets the pages don’t list. Paste other set links in Import, or pick an online AI in Settings → AI.".into();
                }
            }
            Err(e) => note = e,
        },
        Err(e) => note = e,
    }
    let ai_sets = profile.sets.len() - known;
    let creds = credentials_for(&app, &profile.url).await?;
    let state = app.state::<AppState>();
    let mut playlists = vec![];
    let mut songs = profile.tracks.len();
    let total = profile.sets.len().min(50) + 1;
    for (n, set) in profile.sets.iter().take(50).enumerate() {
        progress(&app, "soundcloud", n + 1, total, set);
        let Ok((name, remote)) = metadata::import_playlist(&client, set, &creds).await else { continue };
        songs += remote.len();
        let mut lib = state.library.lock().unwrap();
        let pl = metadata::match_playlist(&name, "soundcloud", set, remote, &mut lib.tracks);
        lib.playlists.retain(|p| p.id != pl.id);
        lib.playlists.push(pl.clone());
        playlists.push(pl);
    }
    // The latest tracks: their pages have the covers the profile list leaves out.
    let mut recent = std::mem::take(&mut profile.tracks);
    for t in recent.iter_mut() {
        if let Some(u) = t.url.clone() {
            t.artwork_url = soundcloud::artwork_of(&client, &u).await;
        }
    }
    let recent_ids = {
        let mut lib = state.library.lock().unwrap();
        metadata::match_playlist(&profile.name, "soundcloud", &profile.url, recent, &mut lib.tracks).track_ids
    };
    let mut ids: Vec<String> = playlists.iter().flat_map(|p| p.track_ids.iter().cloned()).chain(recent_ids).collect();
    ids.sort();
    ids.dedup();
    for (n, id) in ids.iter().enumerate() {
        if let Ok(t) = apply_candidate(app.clone(), id.clone(), 0, true).await {
            emit_tracks(&app, vec![t]);
        }
        progress(&app, "soundcloud", n + 1, ids.len().max(1), "");
    }
    Ok(SoundcloudSummary { name: profile.name, sets: playlists.len(), ai_sets, songs, matched: ids.len(), playlists, note })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct FoundLibrary {
    app: String,
    path: String,
}

/// DJ libraries in their usual places, and a Serato library on the open stick.
#[tauri::command]
async fn find_libraries(app: AppHandle) -> Result<Vec<FoundLibrary>, String> {
    // Off the main thread, which draws the window: this reads files, maybe from a USB stick.
    tauri::async_runtime::spawn_blocking(move || find_libraries_now(&app.state::<AppState>())).await.map_err(|e| e.to_string())
}

fn find_libraries_now(state: &AppState) -> Vec<FoundLibrary> {
    let mut found = deckprep_core::import::find();
    if let Some(root) = state.library.lock().unwrap().root.clone() {
        if root.join("_Serato_").join("database V2").is_file() {
            found.insert(0, ("serato".into(), root.join("_Serato_")));
        }
    }
    found.into_iter().map(|(app, p)| FoundLibrary { app, path: p.to_string_lossy().into_owned() }).collect()
}

/// Brings a rekordbox, Traktor or Serato library into the open tracks, for review.
#[tauri::command]
async fn import_library(app: AppHandle, path: String) -> Result<deckprep_core::import::Summary, String> {
    use deckprep_core::import;
    let path = PathBuf::from(path);
    let collection = tauri::async_runtime::spawn_blocking(move || import::read(&path)).await.map_err(|e| e.to_string())??;
    let state = app.state::<AppState>();
    let (summary, changed) = {
        let mut lib = state.library.lock().unwrap();
        let serato = collection.app == "serato";
        let cues = |p: &std::path::Path| import::serato::cues_in(p);
        let (summary, playlists) = import::apply(&collection, &mut lib.tracks, if serato { Some(&cues) } else { None });
        for pl in playlists {
            lib.playlists.retain(|p| p.id != pl.id);
            lib.playlists.push(pl);
        }
        let changed: Vec<TrackItem> = lib.tracks.iter().filter(|t| summary.ids.contains(&t.id)).cloned().collect();
        (summary, changed)
    };
    emit_tracks(&app, changed);
    Ok(summary)
}

#[tauri::command]
fn remove_playlist(state: State<AppState>, id: String) {
    state.library.lock().unwrap().playlists.retain(|p| p.id != id);
}

#[tauri::command]
async fn ai_names(app: AppHandle, ids: Vec<String>) -> Result<Vec<TrackItem>, String> {
    let state = app.state::<AppState>();
    let provider = ai_provider_now(&app).await?;
    let items: Vec<(String, ai::Item)> = state
        .library
        .lock()
        .unwrap()
        .tracks
        .iter()
        .filter(|t| ids.contains(&t.id))
        .map(|t| (t.id.clone(), ai::Item { file_name: t.file_name.clone(), folder: t.folder.clone(), artist: t.current.artist.clone(), title: t.current.title.clone() }))
        .collect();
    progress(&app, "ai", 0, items.len(), "");
    let only: Vec<ai::Item> = items.iter().map(|(_, i)| i.clone()).collect();
    let guesses = guess_names(&provider, &only).await?;
    let mut out = vec![];
    for g in guesses {
        let Some((id, _)) = items.get(g.index as usize) else { continue };
        if let Ok(t) = with_track(&state, id, |t| {
            if !g.title.is_empty() {
                t.proposed.title = if g.mix.is_empty() { g.title.clone() } else { format!("{} ({})", g.title, g.mix) };
            }
            if !g.artist.is_empty() {
                t.proposed.artist = g.artist.clone();
            }
            if !g.genre.is_empty() && t.proposed.genre.is_empty() {
                t.proposed.genre = g.genre.clone();
            }
            t.clone()
        }) {
            out.push(t);
        }
    }
    progress(&app, "ai", out.len(), out.len(), "");
    Ok(out)
}

#[tauri::command]
async fn apply_changes(app: AppHandle) -> Result<export::Report, String> {
    let state = app.state::<AppState>();
    let opts = state.settings.lock().unwrap().export_options();
    let (root, mut tracks, mut playlists, planner) = {
        let lib = state.library.lock().unwrap();
        (lib.root.clone().ok_or("Open a stick or folder first")?, lib.tracks.clone(), lib.playlists.clone(), lib.planner.clone())
    };
    // Smart crates go onto the stick as playlists of the tracks they hold now.
    // The copy an earlier Apply wrote is replaced, so the stick follows the crate's rules.
    for c in &planner.crates {
        let ids = plan::crate_ids(c, &tracks);
        playlists.retain(|p| !(p.source == "stick" && p.name == c.name));
        if !ids.is_empty() && !playlists.iter().any(|p| p.name == c.name) {
            playlists.push(Playlist { id: format!("smart:{}", c.id), name: c.name.clone(), source: "smart".into(), url: None, track_ids: ids, missing: vec![] });
        }
    }
    let cache = settings::cache_dir();
    let app2 = app.clone();
    let root2 = root.clone();
    state.applying.store(true, Ordering::SeqCst);
    let report = tauri::async_runtime::spawn_blocking(move || {
        let report = export::export(&root2, &mut tracks, &playlists, &opts, &cache, &|p| progress(&app2, &format!("export-{}", p.stage), p.done, p.total, &p.current))?;
        // Writing tags changes a file's modification time, the analysis cache's key: cache it again.
        for t in &tracks {
            if let Some(a) = &t.analysis {
                deckprep_core::analyze::save_analysis(&cache, Path::new(&t.path), a);
            }
        }
        Ok::<_, String>(report)
    })
    .await
    .map_err(|e| e.to_string())
    .and_then(|r| r)
    .inspect_err(|_| state.applying.store(false, Ordering::SeqCst))?;
    // Applied: what's left unapplied is saved again from the new state.
    session::remove(&session::file(&settings::cache_dir(), &root));
    // Playlists a linked stick's sync brought are in this stick's library now.
    if Path::new(&report.destination) == root {
        let _ = std::fs::remove_file(deckprep_core::sync::synced_file(&root));
    }
    // Sets, gigs and crates travel with the stick.
    if planner != Default::default() {
        let _ = deckprep_core::planner::save(&deckprep_core::planner::stick_file(&root), &planner);
    }
    // Read the result back, so every status reflects what's on the stick now.
    let _ = open_library(app.clone(), root.to_string_lossy().to_string()).await;
    state.applying.store(false, Ordering::SeqCst);
    Ok(report)
}

// ---------- Linked sticks ----------

/// Links two sticks (by path), so they sync when both are plugged in. A stick has one partner.
#[tauri::command]
fn link_sticks(app: AppHandle, a: String, b: String) -> Result<(), String> {
    use deckprep_core::sync;
    let (pa, pb) = (PathBuf::from(&a), PathBuf::from(&b));
    let (ida, idb) = (sync::ensure_id(&pa).map_err(|e| e.to_string())?, sync::ensure_id(&pb).map_err(|e| e.to_string())?);
    if ida == idb {
        return Err("That's the same stick.".into());
    }
    let name = |p: &Path| p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| p.to_string_lossy().to_string());
    {
        let state = app.state::<AppState>();
        let mut s = state.settings.lock().unwrap();
        s.links.retain(|l| ![&l.a, &l.b].iter().any(|x| **x == ida || **x == idb));
        s.links.push(settings::Link { a: ida, b: idb, a_name: name(&pa), b_name: name(&pb), synced: None });
        settings::save(&s).map_err(|e| e.to_string())?;
    }
    settings_changed(&app);
    Ok(())
}

#[tauri::command]
fn unlink_sticks(app: AppHandle, id: String) -> Result<(), String> {
    {
        let state = app.state::<AppState>();
        let mut s = state.settings.lock().unwrap();
        s.links.retain(|l| l.a != id && l.b != id);
        settings::save(&s).map_err(|e| e.to_string())?;
    }
    settings_changed(&app);
    Ok(())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SyncPlan {
    /// Files to copy to a and to b, and their size.
    copy: [usize; 2],
    bytes: [u64; 2],
    /// Files to move aside on a and on b (removed on the other).
    remove: [usize; 2],
    conflicts: Vec<String>,
}

/// What syncing two linked sticks will do, before anything is written.
#[tauri::command]
async fn sync_plan(a: String, b: String) -> Result<SyncPlan, String> {
    use deckprep_core::sync::{self, Step};
    tauri::async_runtime::spawn_blocking(move || {
        let p = sync::plan(Path::new(&a), Path::new(&b)).map_err(|e| e.to_string())?;
        let mut out = SyncPlan { copy: [0, 0], bytes: p.bytes, remove: [0, 0], conflicts: p.conflicts };
        for s in &p.steps {
            match s {
                Step::Copy { from, .. } => out.copy[1 - *from as usize] += 1,
                Step::Remove { from, .. } => out.remove[1 - *from as usize] += 1,
            }
        }
        Ok(out)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Makes two linked sticks match: music, playlists, sets, gigs and crates (sync.rs).
#[tauri::command]
async fn sync_sticks(app: AppHandle, a: String, b: String) -> Result<deckprep_core::sync::Report, String> {
    use deckprep_core::{planner, sync};
    let state = app.state::<AppState>();
    let (pa, pb) = (PathBuf::from(&a), PathBuf::from(&b));
    let cache = settings::cache_dir();
    // The open library's unapplied playlists and planner edits count too.
    let (open_root, open_playlists, open_planner) = {
        let lib = state.library.lock().unwrap();
        (lib.root.clone(), lib.playlists.iter().filter(|p| p.source != "folder" && p.source != "stick").cloned().collect::<Vec<_>>(), lib.planner.clone())
    };
    for root in [&pa, &pb] {
        let latest = if open_root.as_ref() == Some(root) { Some(open_planner.clone()) } else { planner::load(&planner::cache_file(&cache, root)) };
        if let Some(p) = latest.filter(|p| *p != Default::default()) {
            let _ = planner::save(&planner::stick_file(root), &p);
        }
    }
    let app2 = app.clone();
    let (pa2, pb2, open2) = (pa.clone(), pb.clone(), open_root.clone());
    let report = tauri::async_runtime::spawn_blocking(move || {
        let lists = |root: &Path| {
            let mut v = sync::stick_playlists(root);
            if open2.as_deref() == Some(root) {
                for p in &open_playlists {
                    v.retain(|x| x.name != p.name);
                    v.push(p.clone());
                }
            }
            v
        };
        let (la, lb) = (lists(&pa2), lists(&pb2));
        sync::sync(&pa2, &pb2, [&la, &lb], &|p| progress(&app2, "sync", p.done, p.total, &p.current)).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())??;
    // The merged planner replaces the cached working copies, so it's what the app shows.
    if let Some(joined) = planner::load(&planner::stick_file(&pa)) {
        for root in [&pa, &pb] {
            let _ = planner::save(&planner::cache_file(&cache, root), &joined);
        }
    }
    {
        let (ida, idb) = (sync::read_id(&pa), sync::read_id(&pb));
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).ok();
        let mut s = state.settings.lock().unwrap();
        for l in s.links.iter_mut().filter(|l| [Some(&l.a), Some(&l.b)].contains(&ida.as_ref()) && [Some(&l.a), Some(&l.b)].contains(&idb.as_ref())) {
            l.synced = now;
        }
        let _ = settings::save(&s);
    }
    settings_changed(&app);
    // An open stick shows what it has now.
    if let Some(root) = open_root.filter(|r| *r == pa || *r == pb) {
        let _ = open_library(app.clone(), root.to_string_lossy().to_string()).await;
    }
    Ok(report)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_os::init())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(AppState { library: Mutex::new(Library::default()), settings: Mutex::new(settings::load()), applying: AtomicBool::new(false), watcher: Mutex::new(None) })
        .setup(|app| {
            // Auto-save of unapplied work, every few seconds when it changed.
            let handle = app.handle().clone();
            std::thread::spawn(move || {
                let mut last = String::new();
                loop {
                    std::thread::sleep(std::time::Duration::from_secs(3));
                    autosave(&handle.state::<AppState>(), &mut last);
                }
            });
            let window = app.get_webview_window("main").expect("main window");
            // Find out once whether Liquid Glass exists here, then use the user's choice.
            #[cfg(target_os = "macos")]
            apply_material(&window, true);
            let glass = app.state::<AppState>().settings.lock().unwrap().glass;
            apply_material(&window, glass);
            apply_theme(app.handle());
            // macOS: native Settings, toolbar and SF Symbols, through the Swift package.
            #[cfg(target_os = "macos")]
            {
                native::init(app.handle(), on_native);
                if let Ok(ns) = window.ns_window() {
                    native::toolbar_install(ns);
                }
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            plan::mix_points,
            plan::get_planner,
            plan::save_planner,
            plan::plan_chapters,
            plan::crate_tracks,
            plan::make_playlist,
            plan::export_crate,
            get_settings,
            save_settings,
            set_secret,
            open_settings,
            show_tour,
            system_icons,
            native_toolbar,
            native_inspector,
            native_import,
            native_apply,
            link_sticks,
            unlink_sticks,
            sync_plan,
            sync_sticks,
            test_ai,
            set_artwork_data,
            open_help,
            forget_secrets,
            clear_cache,
            cache_size,
            list_volumes,
            open_library,
            get_library,
            update_track,
            update_tracks,
            revert_track,
            set_cues,
            suggest_cues,
            suggest_cues_many,
            trash_tracks,
            restore_session,
            discard_session,
            connect_ai,
            connect_spotify,
            connect_soundcloud,
            show_about,
            analyze_tracks,
            lookup_tracks,
            apply_candidate,
            set_artwork,
            clear_artwork,
            import_playlist,
            lookup_soundcloud_track,
            soundcloud_profile_lookup,
            find_libraries,
            get_waveform,
            import_library,
            remove_playlist,
            ai_names,
            apply_changes,
        ])
        .build(tauri::generate_context!())
        .expect("error while running Deckprep")
        .run(|app, event| {
            // Quitting: save the last seconds of unapplied work too.
            if let tauri::RunEvent::Exit = event {
                autosave(&app.state::<AppState>(), &mut String::new());
            }
        });
}
