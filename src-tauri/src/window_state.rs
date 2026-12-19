use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;
use tauri::{AppHandle, Manager, Window};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct SavedWindowState {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub maximized: bool,
}

impl Default for SavedWindowState {
    fn default() -> Self {
        Self {
            x: 100,
            y: 80,
            width: 1280,
            height: 820,
            maximized: false,
        }
    }
}

pub struct WindowStateStore(pub Mutex<SavedWindowState>);

pub fn window_state_file_path() -> PathBuf {
    let base = std::env::var("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("."));
    base.join("Gemini Desktop").join("window-state.json")
}

#[cfg(windows)]
fn is_position_on_virtual_screen(x: i32, y: i32, width: u32, height: u32) -> bool {
    use windows::Win32::UI::WindowsAndMessaging::{
        GetSystemMetrics, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN,
        SM_YVIRTUALSCREEN,
    };
    unsafe {
        let vx = GetSystemMetrics(SM_XVIRTUALSCREEN);
        let vy = GetSystemMetrics(SM_YVIRTUALSCREEN);
        let vw = GetSystemMetrics(SM_CXVIRTUALSCREEN);
        let vh = GetSystemMetrics(SM_CYVIRTUALSCREEN);
        if vw <= 0 || vh <= 0 {
            return true;
        }
        let w = width as i32;
        let h = height as i32;
        // Assicura che almeno 60px della finestra siano visibili nel virtual screen
        x + w > vx + 60 && x < vx + vw - 60 && y + h > vy + 60 && y < vy + vh - 60 && y >= vy - 40
    }
}

#[cfg(not(windows))]
fn is_position_on_virtual_screen(_x: i32, _y: i32, _width: u32, _height: u32) -> bool {
    true
}

impl SavedWindowState {
    pub fn load() -> Option<Self> {
        let path = window_state_file_path();
        let content = fs::read_to_string(&path).ok()?;
        let parsed = serde_json::from_str::<SavedWindowState>(&content).ok()?;
        if parsed.width < 480 || parsed.height < 600 {
            return None;
        }
        if !is_position_on_virtual_screen(parsed.x, parsed.y, parsed.width, parsed.height) {
            return None;
        }
        Some(parsed)
    }

    pub fn save(&self) -> Result<(), String> {
        let path = window_state_file_path();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let json = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        let tmp_path = path.with_extension("json.tmp");
        fs::write(&tmp_path, &json).map_err(|e| e.to_string())?;
        if fs::rename(&tmp_path, &path).is_err() {
            fs::write(&path, &json).map_err(|e| e.to_string())?;
            let _ = fs::remove_file(&tmp_path);
        }
        Ok(())
    }
}

pub fn capture_window_state(window: &Window, store: &WindowStateStore) {
    if window.is_minimized().unwrap_or(false) {
        return;
    }
    let maximized = window.is_maximized().unwrap_or(false);
    let scale = window.scale_factor().unwrap_or(1.0).max(0.5);

    let Ok(mut guard) = store.0.lock() else {
        return;
    };
    guard.maximized = maximized;

    if !maximized {
        if let Ok(pos) = window.outer_position() {
            let lpos = pos.to_logical::<f64>(scale);
            guard.x = lpos.x.round() as i32;
            guard.y = lpos.y.round() as i32;
        }
        if let Ok(size) = window.inner_size() {
            let lsize = size.to_logical::<f64>(scale);
            let w = lsize.width.round() as u32;
            let h = lsize.height.round() as u32;
            if w >= 480 && h >= 600 {
                guard.width = w;
                guard.height = h;
            }
        }
    }
}

pub fn flush_window_state(app: &AppHandle) {
    if let Some(window) = app.get_window("main") {
        if let Some(store) = app.try_state::<WindowStateStore>() {
            capture_window_state(&window, &store);
            if let Ok(guard) = store.0.lock() {
                let _ = guard.save();
            }
        }
    } else if let Some(store) = app.try_state::<WindowStateStore>() {
        if let Ok(guard) = store.0.lock() {
            let _ = guard.save();
        }
    }
}
