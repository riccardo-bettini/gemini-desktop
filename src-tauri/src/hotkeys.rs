use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Manager};

use crate::platform;
use crate::settings::SettingsState;

pub struct HotkeyManager {
    thread_id: Mutex<u32>,
    pending_shortcut: Arc<Mutex<String>>,
}

#[cfg(windows)]
const HOTKEY_ID: i32 = 1;
#[cfg(windows)]
const WM_UPDATE_HOTKEY: u32 = 0x8001; // WM_APP + 1

pub fn parse_shortcut(s: &str) -> Option<(u32, u32)> {
    let trimmed = s.trim();
    if trimmed.is_empty() {
        return None;
    }

    // MOD_ALT=0x0001, MOD_CONTROL=0x0002, MOD_SHIFT=0x0004, MOD_WIN=0x0008, MOD_NOREPEAT=0x4000
    let mut mods: u32 = 0;
    let mut vk: Option<u32> = None;

    for raw_part in trimmed.split('+') {
        let part = raw_part.trim().to_ascii_lowercase();
        if part.is_empty() {
            continue;
        }
        match part.as_str() {
            "ctrl" | "control" => mods |= 0x0002,
            "alt" => mods |= 0x0001,
            "shift" | "maiusc" => mods |= 0x0004,
            "super" | "win" | "meta" | "os" => mods |= 0x0008,
            other => {
                vk = parse_vk_key(other);
            }
        }
    }

    if mods == 0 {
        return None;
    }
    let key_code = vk?;
    Some((mods | 0x4000, key_code))
}

fn parse_vk_key(k: &str) -> Option<u32> {
    if k.len() == 1 {
        let ch = k.chars().next()?;
        if ch.is_ascii_alphabetic() {
            return Some(ch.to_ascii_uppercase() as u32);
        }
        if ch.is_ascii_digit() {
            return Some(ch as u32);
        }
    }

    if let Some(rest) = k.strip_prefix('f') {
        if let Ok(num) = rest.parse::<u32>() {
            if (1..=12).contains(&num) {
                return Some(0x70 + (num - 1));
            }
        }
    }

    match k {
        "space" | "barra spaziatrice" | "barra spaz." => Some(0x20),
        "tab" => Some(0x09),
        "enter" | "return" => Some(0x0D),
        "escape" | "esc" => Some(0x1B),
        "backspace" => Some(0x08),
        "delete" | "del" | "canc" => Some(0x2E),
        "insert" | "ins" => Some(0x2D),
        "home" => Some(0x24),
        "end" | "fine" => Some(0x23),
        "pageup" | "pgup" => Some(0x21),
        "pagedown" | "pgdn" => Some(0x22),
        "arrowup" | "up" => Some(0x26),
        "arrowdown" | "down" => Some(0x28),
        "arrowleft" | "left" => Some(0x25),
        "arrowright" | "right" => Some(0x27),
        _ => None,
    }
}

impl HotkeyManager {
    #[cfg(windows)]
    pub fn start(app: AppHandle, initial_shortcut: String) -> Self {
        use std::sync::mpsc;
        use windows::Win32::Foundation::{LPARAM, WPARAM};
        use windows::Win32::System::Threading::GetCurrentThreadId;
        use windows::Win32::UI::Input::KeyboardAndMouse::{
            RegisterHotKey, UnregisterHotKey, HOT_KEY_MODIFIERS,
        };
        use windows::Win32::UI::WindowsAndMessaging::{
            GetMessageW, PeekMessageW, MSG, PM_NOREMOVE, WM_HOTKEY,
        };

        let pending_shortcut = Arc::new(Mutex::new(initial_shortcut.clone()));
        let pending_clone = Arc::clone(&pending_shortcut);
        let (tx, rx) = mpsc::channel::<u32>();

        std::thread::spawn(move || unsafe {
            let mut msg = MSG::default();
            let _ = PeekMessageW(&mut msg, None, 0, 0, PM_NOREMOVE);
            let tid = GetCurrentThreadId();
            let _ = tx.send(tid);

            if let Some((mods, vk)) = parse_shortcut(&initial_shortcut) {
                if let Err(e) = RegisterHotKey(None, HOTKEY_ID, HOT_KEY_MODIFIERS(mods), vk) {
                    eprintln!(
                        "[Gemini Desktop] RegisterHotKey '{}' fallita: {:?}",
                        initial_shortcut, e
                    );
                }
            }

            while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                if msg.message == WM_UPDATE_HOTKEY {
                    let _ = UnregisterHotKey(None, HOTKEY_ID);
                    let next = pending_clone
                        .lock()
                        .map(|g| g.clone())
                        .unwrap_or_default();
                    if let Some((mods, vk)) = parse_shortcut(&next) {
                        if let Err(e) = RegisterHotKey(None, HOTKEY_ID, HOT_KEY_MODIFIERS(mods), vk) {
                            eprintln!("[Gemini Desktop] RegisterHotKey '{}' fallita: {:?}", next, e);
                        }
                    }
                } else if msg.message == WM_HOTKEY && msg.wParam == WPARAM(HOTKEY_ID as usize) {
                    platform::debug_log(&app, "Scorciatoia globale WM_HOTKEY ricevuta");
                    let app_clone = app.clone();
                    let _ = app.run_on_main_thread(move || {
                        let disable_fs = app_clone
                            .try_state::<SettingsState>()
                            .and_then(|st| st.0.lock().ok().map(|s| s.disable_shortcut_fullscreen))
                            .unwrap_or(true);

                        if disable_fs {
                            let own_hwnd = app_clone
                                .get_window("main")
                                .and_then(|w| w.hwnd().ok())
                                .map(|h| h.0 as isize);
                            if platform::is_foreground_fullscreen(own_hwnd) {
                                platform::debug_log(
                                    &app_clone,
                                    "Scorciatoia globale ignorata: app a schermo intero in primo piano",
                                );
                                return;
                            }
                        }

                        platform::toggle_main_from_hotkey(&app_clone);
                    });
                }
                let _ = LPARAM(0);
            }
        });

        let tid = rx.recv().unwrap_or(0);
        Self {
            thread_id: Mutex::new(tid),
            pending_shortcut,
        }
    }

    #[cfg(not(windows))]
    pub fn start(_app: AppHandle, initial_shortcut: String) -> Self {
        Self {
            thread_id: Mutex::new(0),
            pending_shortcut: Arc::new(Mutex::new(initial_shortcut)),
        }
    }

    #[cfg(windows)]
    pub fn update(&self, new_shortcut: &str) {
        use windows::Win32::Foundation::{LPARAM, WPARAM};
        use windows::Win32::UI::WindowsAndMessaging::PostThreadMessageW;

        if let Ok(mut guard) = self.pending_shortcut.lock() {
            *guard = new_shortcut.to_string();
        }
        if let Ok(tid) = self.thread_id.lock() {
            if *tid != 0 {
                unsafe {
                    let _ = PostThreadMessageW(*tid, WM_UPDATE_HOTKEY, WPARAM(0), LPARAM(0));
                }
            }
        }
    }

    #[cfg(not(windows))]
    pub fn update(&self, new_shortcut: &str) {
        if let Ok(mut guard) = self.pending_shortcut.lock() {
            *guard = new_shortcut.to_string();
        }
    }
}
