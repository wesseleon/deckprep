//! Removable drives and other mounted volumes, for the "Sticks" list.

use serde::Serialize;
use std::path::{Path, PathBuf};

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Volume {
    pub path: String,
    pub name: String,
    /// A rekordbox-style export is already on it.
    pub has_export: bool,
    /// Its id, if it was ever linked to another stick.
    pub stick_id: Option<String>,
}

fn volume(p: PathBuf) -> Volume {
    Volume {
        name: p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| p.to_string_lossy().to_string()),
        has_export: p.join("PIONEER").is_dir(),
        stick_id: deckprep_core::sync::read_id(&p),
        path: p.to_string_lossy().to_string(),
    }
}

/// macOS: volumes Finder hides, such as the Mac's own Recovery volume, are mounted "nobrowse".
#[cfg(target_os = "macos")]
fn browsable(p: &Path) -> bool {
    use std::os::unix::ffi::OsStrExt;
    let Ok(c) = std::ffi::CString::new(p.as_os_str().as_bytes()) else { return true };
    let mut st: libc::statfs = unsafe { std::mem::zeroed() };
    if unsafe { libc::statfs(c.as_ptr(), &mut st) } != 0 {
        return true;
    }
    st.f_flags & (libc::MNT_DONTBROWSE as u32) == 0
}

fn children(dir: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(dir).map(|r| r.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.is_dir()).collect()).unwrap_or_default()
}

pub fn list() -> Vec<Volume> {
    let mut out: Vec<PathBuf> = vec![];
    #[cfg(target_os = "macos")]
    {
        // The boot disk shows up in /Volumes as a link to /.
        out.extend(children(Path::new("/Volumes")).into_iter().filter(|p| std::fs::canonicalize(p).map(|c| c != Path::new("/")).unwrap_or(true)).filter(|p| browsable(p)));
    }
    #[cfg(target_os = "linux")]
    {
        if let Ok(user) = std::env::var("USER") {
            out.extend(children(&Path::new("/media").join(&user)));
            out.extend(children(&Path::new("/run/media").join(&user)));
        }
        out.extend(children(Path::new("/mnt")));
    }
    #[cfg(target_os = "windows")]
    {
        for letter in b'D'..=b'Z' {
            let p = PathBuf::from(format!("{}:\\", letter as char));
            if p.exists() {
                out.push(p);
            }
        }
    }
    let _ = children; // unused on some platforms
    let mut v: Vec<Volume> = out.into_iter().map(volume).collect();
    v.sort_by(|a, b| b.has_export.cmp(&a.has_export).then(a.name.to_lowercase().cmp(&b.name.to_lowercase())));
    v
}

/// Linux: symbolic icons from the desktop's icon theme (then Adwaita, then hicolor), as SVG data URLs.
/// Each name may list fallbacks: "drive-removable-media-symbolic|drive-harddisk-symbolic".
#[cfg(target_os = "linux")]
pub fn theme_icons(names: &[String]) -> std::collections::HashMap<String, String> {
    use std::path::PathBuf;
    let theme = std::process::Command::new("gsettings")
        .args(["get", "org.gnome.desktop.interface", "icon-theme"])
        .output()
        .ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().trim_matches('\'').to_string())
        .filter(|t| !t.is_empty());
    let mut dirs: Vec<PathBuf> = std::env::var("XDG_DATA_DIRS")
        .unwrap_or_else(|_| "/usr/local/share:/usr/share".into())
        .split(':')
        .map(|d| PathBuf::from(d).join("icons"))
        .collect();
    if let Some(h) = dirs::data_dir() {
        dirs.insert(0, h.join("icons"));
    }
    let themes: Vec<String> = theme.into_iter().chain(["Adwaita".to_string(), "hicolor".to_string()]).collect();
    fn find(dir: &std::path::Path, file: &str, depth: u8) -> Option<PathBuf> {
        let rd = std::fs::read_dir(dir).ok()?;
        let mut subs = vec![];
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                subs.push(p);
            } else if p.file_name().and_then(|n| n.to_str()) == Some(file) {
                return Some(p);
            }
        }
        if depth == 0 {
            return None;
        }
        subs.iter().find_map(|s| find(s, file, depth - 1))
    }
    let mut out = std::collections::HashMap::new();
    'names: for key in names {
        for name in key.split('|') {
            let file = format!("{name}.svg");
            for t in &themes {
                for d in &dirs {
                    if let Some(p) = find(&d.join(t), &file, 3) {
                        if let Ok(svg) = std::fs::read(&p) {
                            use base64::Engine;
                            out.insert(key.clone(), format!("data:image/svg+xml;base64,{}", base64::engine::general_purpose::STANDARD.encode(svg)));
                            continue 'names;
                        }
                    }
                }
            }
        }
    }
    out
}
