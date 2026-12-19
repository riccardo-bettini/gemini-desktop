use std::fs;
use std::path::{Path, PathBuf};
use tauri::image::Image;
use tauri::{AppHandle, Manager};

pub const DEFAULT_ICON: &str = "color";

pub fn normalize_icon_id(id: &str) -> &'static str {
    match id {
        "mono_light" => "mono_light",
        "mono_dark" => "mono_dark",
        "tile_white" => "tile_white",
        _ => "color",
    }
}

fn png_128_bytes(id: &str) -> &'static [u8] {
    match normalize_icon_id(id) {
        "mono_light" => include_bytes!("../icons/variants/mono_light-128.png"),
        "mono_dark" => include_bytes!("../icons/variants/mono_dark-128.png"),
        "tile_white" => include_bytes!("../icons/variants/tile_white-128.png"),
        _ => include_bytes!("../icons/variants/color-128.png"),
    }
}

fn png_32_bytes(id: &str) -> &'static [u8] {
    match normalize_icon_id(id) {
        "mono_light" => include_bytes!("../icons/variants/mono_light-32.png"),
        "mono_dark" => include_bytes!("../icons/variants/mono_dark-32.png"),
        "tile_white" => include_bytes!("../icons/variants/tile_white-32.png"),
        _ => include_bytes!("../icons/variants/color-32.png"),
    }
}

fn ico_bytes(id: &str) -> &'static [u8] {
    match normalize_icon_id(id) {
        "mono_light" => include_bytes!("../icons/variants/mono_light.ico"),
        "mono_dark" => include_bytes!("../icons/variants/mono_dark.ico"),
        "tile_white" => include_bytes!("../icons/variants/tile_white.ico"),
        _ => include_bytes!("../icons/variants/color.ico"),
    }
}

pub fn load_window_icon(id: &str) -> tauri::Result<Image<'static>> {
    Image::from_bytes(png_128_bytes(id))
}

pub fn load_tray_icon(id: &str) -> tauri::Result<Image<'static>> {
    Image::from_bytes(png_32_bytes(id))
}

pub fn icons_appdata_dir() -> PathBuf {
    let base = std::env::var("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("."));
    base.join("Gemini Desktop").join("icons")
}

pub fn materialize_ico(id: &str) -> Result<PathBuf, String> {
    let norm = normalize_icon_id(id);
    let dir = icons_appdata_dir();
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let path = dir.join(format!("{norm}.ico"));
    let bytes = ico_bytes(norm);
    let needs_write = match fs::read(&path) {
        Ok(existing) => existing != bytes,
        Err(_) => true,
    };
    if needs_write {
        fs::write(&path, bytes).map_err(|e| e.to_string())?;
    }
    Ok(path)
}

pub fn apply_runtime_icon(app: &AppHandle, icon_id: &str) {
    let norm = normalize_icon_id(icon_id);

    if let Some(window) = app.get_window("main") {
        match load_window_icon(norm) {
            Ok(img) => {
                if let Err(e) = window.set_icon(img) {
                    eprintln!("[Gemini Desktop] window.set_icon failed: {e}");
                }
            }
            Err(e) => eprintln!("[Gemini Desktop] load_window_icon failed: {e}"),
        }
    }

    if let Some(tray) = app.tray_by_id("main-tray") {
        match load_tray_icon(norm) {
            Ok(img) => {
                if let Err(e) = tray.set_icon(Some(img)) {
                    eprintln!("[Gemini Desktop] tray.set_icon failed: {e}");
                }
            }
            Err(e) => eprintln!("[Gemini Desktop] load_tray_icon failed: {e}"),
        }
    }
}

pub fn apply_icon_and_shortcuts(app: &AppHandle, icon_id: &str) {
    apply_runtime_icon(app, icon_id);
    match materialize_ico(icon_id) {
        Ok(ico_path) => {
            let updated = update_shortcuts_icon(&ico_path);
            if updated > 0 {
                eprintln!("[Gemini Desktop] Updated {updated} shortcut icon(s) -> {}", ico_path.display());
            }
        }
        Err(e) => eprintln!("[Gemini Desktop] materialize_ico failed: {e}"),
    }
}

#[cfg(windows)]
fn candidate_shortcut_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Ok(appdata) = std::env::var("APPDATA") {
        dirs.push(
            PathBuf::from(appdata)
                .join("Microsoft")
                .join("Windows")
                .join("Start Menu")
                .join("Programs"),
        );
    }
    if let Ok(userprofile) = std::env::var("USERPROFILE") {
        let up = PathBuf::from(&userprofile);
        dirs.push(up.join("Desktop"));
        dirs.push(up.join("OneDrive").join("Desktop"));
    }
    if let Ok(onedrive) = std::env::var("OneDrive") {
        dirs.push(PathBuf::from(onedrive).join("Desktop"));
    }
    dirs
}

#[cfg(windows)]
fn collect_gemini_lnks(dir: &Path, out: &mut Vec<PathBuf>, depth: u8) {
    if depth > 2 || !dir.is_dir() {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if depth < 2 {
                collect_gemini_lnks(&path, out, depth + 1);
            }
            continue;
        }
        let is_lnk = path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("lnk"));
        if !is_lnk {
            continue;
        }
        let name_match = path
            .file_stem()
            .and_then(|s| s.to_str())
            .is_some_and(|s| s.to_ascii_lowercase().contains("gemini desktop"));
        if name_match && !out.contains(&path) {
            out.push(path);
        }
    }
}

#[cfg(windows)]
pub fn update_shortcuts_icon(ico_path: &Path) -> usize {
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoUninitialize, IPersistFile, CLSCTX_INPROC_SERVER,
        COINIT_APARTMENTTHREADED, STGM_READWRITE,
    };
    use windows::Win32::UI::Shell::{
        IShellLinkW, SHChangeNotify, ShellLink, SHCNE_ASSOCCHANGED, SHCNF_IDLIST,
    };
    use windows_core::{Interface, PCWSTR};

    let mut lnks = Vec::new();
    for dir in candidate_shortcut_dirs() {
        collect_gemini_lnks(&dir, &mut lnks, 0);
    }
    if lnks.is_empty() {
        return 0;
    }

    let ico_wide: Vec<u16> = ico_path
        .to_string_lossy()
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();

    let mut updated = 0usize;
    unsafe {
        let com_hr = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let should_uninit = com_hr.is_ok();

        for lnk in &lnks {
            let lnk_wide: Vec<u16> = lnk
                .to_string_lossy()
                .encode_utf16()
                .chain(std::iter::once(0))
                .collect();

            let Ok(shell_link) =
                CoCreateInstance::<_, IShellLinkW>(&ShellLink, None, CLSCTX_INPROC_SERVER)
            else {
                continue;
            };
            let Ok(persist) = shell_link.cast::<IPersistFile>() else {
                continue;
            };
            if persist
                .Load(PCWSTR::from_raw(lnk_wide.as_ptr()), STGM_READWRITE)
                .is_err()
            {
                continue;
            }
            if shell_link
                .SetIconLocation(PCWSTR::from_raw(ico_wide.as_ptr()), 0)
                .is_err()
            {
                continue;
            }
            if persist
                .Save(PCWSTR::from_raw(lnk_wide.as_ptr()), true)
                .is_ok()
            {
                updated += 1;
            }
        }

        if updated > 0 {
            SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None);
        }

        if should_uninit {
            CoUninitialize();
        }
    }

    updated
}

#[cfg(not(windows))]
pub fn update_shortcuts_icon(_ico_path: &Path) -> usize {
    0
}
