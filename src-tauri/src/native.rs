//! The bridge to the Swift package in native/ (macOS only): SF Symbols for the web view,
//! the SwiftUI Settings window, the NSToolbar of the main window and Apple Intelligence.
//! Swift talks back through one callback, `on_event`, which runs on the main thread.

use std::collections::HashMap;
use std::ffi::{c_char, c_void, CStr, CString};
use std::sync::{Mutex, OnceLock};
use tauri::AppHandle;

type Callback = extern "C" fn(*const c_char, *const c_char);
type Reply = extern "C" fn(u64, bool, *const c_char);

unsafe extern "C" {
    fn dp_set_callback(cb: Callback);
    fn dp_free(p: *mut c_void);
    fn dp_symbol_png(name: *const c_char, points: f64, weight: i32, out_len: *mut usize) -> *mut c_void;
    fn dp_settings_show(json: *const c_char, pane: *const c_char);
    fn dp_settings_update(json: *const c_char);
    fn dp_toolbar_install(window: *mut c_void);
    fn dp_toolbar_update(json: *const c_char);
    fn dp_tour_show(json: *const c_char);
    fn dp_about_show(json: *const c_char);
    fn dp_set_accent(name: *const c_char);
    fn dp_inspector_update(json: *const c_char);
    fn dp_import_update(json: *const c_char);
    fn dp_apply_update(json: *const c_char);
    fn dp_apple_ai_status() -> *mut c_char;
    fn dp_apple_ai_ask(prompt: *const c_char, token: u64, reply: Reply);
}

static APP: OnceLock<AppHandle> = OnceLock::new();
type Handler = Box<dyn Fn(&AppHandle, &str, serde_json::Value) + Send + Sync>;
static HANDLER: OnceLock<Handler> = OnceLock::new();

extern "C" fn on_event(kind: *const c_char, json: *const c_char) {
    let (kind, json) = unsafe { (CStr::from_ptr(kind).to_string_lossy().into_owned(), CStr::from_ptr(json).to_string_lossy().into_owned()) };
    let value = serde_json::from_str(&json).unwrap_or(serde_json::Value::Null);
    if let (Some(app), Some(h)) = (APP.get(), HANDLER.get()) {
        h(app, &kind, value);
    }
}

/// Call once, on the main thread, before anything else here.
pub fn init(app: &AppHandle, handler: impl Fn(&AppHandle, &str, serde_json::Value) + Send + Sync + 'static) {
    let _ = APP.set(app.clone());
    let _ = HANDLER.set(Box::new(handler));
    unsafe { dp_set_callback(on_event) };
}

fn cstr(s: &str) -> CString {
    CString::new(s.replace('\0', "")).unwrap()
}

/// SF Symbols as PNG data URLs, by name. Missing symbols are left out.
pub fn symbols(names: &[String], points: f64, weight: i32) -> HashMap<String, String> {
    use base64::Engine;
    let mut out = HashMap::new();
    for n in names {
        let mut len = 0usize;
        let p = unsafe { dp_symbol_png(cstr(n).as_ptr(), points, weight, &mut len) };
        if p.is_null() {
            continue;
        }
        let bytes = unsafe { std::slice::from_raw_parts(p as *const u8, len) }.to_vec();
        unsafe { dp_free(p) };
        out.insert(n.clone(), format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(bytes)));
    }
    out
}

pub fn settings_show(view: &serde_json::Value, pane: &str) {
    unsafe { dp_settings_show(cstr(&view.to_string()).as_ptr(), cstr(pane).as_ptr()) }
}

pub fn settings_update(view: &serde_json::Value) {
    unsafe { dp_settings_update(cstr(&view.to_string()).as_ptr()) }
}

pub fn toolbar_install(ns_window: *mut c_void) {
    unsafe { dp_toolbar_install(ns_window) }
}

pub fn tour_show(view: &serde_json::Value) {
    unsafe { dp_tour_show(cstr(&view.to_string()).as_ptr()) }
}

/// The app's own accent colour for the native parts; "system" follows the Mac.
pub fn set_accent(name: &str) {
    unsafe { dp_set_accent(cstr(name).as_ptr()) }
}

pub fn about_show(view: &serde_json::Value) {
    unsafe { dp_about_show(cstr(&view.to_string()).as_ptr()) }
}

pub fn inspector_update(view: &serde_json::Value) {
    unsafe { dp_inspector_update(cstr(&view.to_string()).as_ptr()) }
}

pub fn import_update(state: &serde_json::Value) {
    unsafe { dp_import_update(cstr(&state.to_string()).as_ptr()) }
}

pub fn apply_update(state: &serde_json::Value) {
    unsafe { dp_apply_update(cstr(&state.to_string()).as_ptr()) }
}

pub fn toolbar_update(state: &serde_json::Value) {
    unsafe { dp_toolbar_update(cstr(&state.to_string()).as_ptr()) }
}

/// "" when Apple Intelligence is ready; else why not.
pub fn apple_ai_status() -> String {
    unsafe {
        let p = dp_apple_ai_status();
        let s = CStr::from_ptr(p).to_string_lossy().into_owned();
        dp_free(p as *mut c_void);
        s
    }
}

static PENDING: OnceLock<Mutex<HashMap<u64, tokio::sync::oneshot::Sender<Result<String, String>>>>> = OnceLock::new();

extern "C" fn on_reply(token: u64, ok: bool, text: *const c_char) {
    let text = unsafe { CStr::from_ptr(text).to_string_lossy().into_owned() };
    if let Some(tx) = PENDING.get().and_then(|m| m.lock().unwrap().remove(&token)) {
        let _ = tx.send(if ok { Ok(text) } else { Err(text) });
    }
}

/// Asks the on-device Apple Intelligence model.
pub async fn apple_ai_ask(prompt: &str) -> Result<String, String> {
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(1);
    let token = NEXT.fetch_add(1, Ordering::Relaxed);
    let (tx, rx) = tokio::sync::oneshot::channel();
    PENDING.get_or_init(Default::default).lock().unwrap().insert(token, tx);
    unsafe { dp_apple_ai_ask(cstr(prompt).as_ptr(), token, on_reply) };
    rx.await.map_err(|_| "Apple Intelligence stopped".to_string())?
}
