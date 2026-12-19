use serde::{Deserialize, Serialize};
use std::sync::Mutex;
use tauri::{AppHandle, Emitter, Manager, State};

use crate::app_icons;
use crate::audio;
use crate::downloads::{self, DownloadsSummary};
use crate::hotkeys::HotkeyManager;
use crate::icons;
use crate::notifications::{self, NotificationItem};
use crate::perf_monitor::{self, PerfSnapshot};
use crate::platform::{self, AppLifecycleState};
use crate::settings::{self, AppSettings, SettingsState};
use crate::theme::{self, AppearanceState};
use crate::window_state;

pub type SharedAppearance = Mutex<AppearanceState>;
pub struct IconPreviewState(pub Mutex<String>);

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AudioDeviceInfo {
    pub id: String,
    pub label: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AudioDevicesCache {
    pub inputs: Vec<AudioDeviceInfo>,
    pub outputs: Vec<AudioDeviceInfo>,
}

pub struct AudioDevicesState(pub Mutex<AudioDevicesCache>);

#[tauri::command]
pub fn get_appearance(state: State<'_, SharedAppearance>) -> AppearanceState {
    state.lock().map(|g| g.clone()).unwrap_or_default()
}

#[tauri::command]
pub fn set_appearance(
    app: AppHandle,
    state: State<'_, SharedAppearance>,
    fancy_style: bool,
    backdrop_mode: String,
    flat_hex_color: String,
) -> Result<AppearanceState, String> {
    let snapshot = {
        let mut guard = state.lock().map_err(|e| e.to_string())?;
        guard.fancy_style = fancy_style;
        guard.backdrop_mode = backdrop_mode;
        guard.flat_hex_color = flat_hex_color;
        guard.clone()
    };

    if let Some(window) = app.get_window("main") {
        theme::apply_backdrop(&window, &snapshot);
    }
    theme::sync_layout(&app, &snapshot, true);

    Ok(snapshot)
}

#[tauri::command]
pub fn set_preview_open(
    app: AppHandle,
    state: State<'_, SharedAppearance>,
    open: bool,
) -> Result<AppearanceState, String> {
    let (snapshot, closed_dl, closed_menu) = {
        let mut guard = state.lock().map_err(|e| e.to_string())?;
        let closed_dl = if open && guard.downloads_open {
            guard.downloads_open = false;
            true
        } else {
            false
        };
        let closed_menu = if open && !guard.toolbar_menu_kind.is_empty() {
            guard.toolbar_menu_kind.clear();
            true
        } else {
            false
        };
        guard.preview_open = open;
        (guard.clone(), closed_dl, closed_menu)
    };

    if closed_dl {
        let _ = app.emit("downloads-popover-changed", false);
    }
    if closed_menu {
        perf_monitor::stop();
        let _ = app.emit(
            "toolbar-menu-changed",
            serde_json::json!({ "kind": "", "anchor_x": 0 }),
        );
    }

    if let Some(gemini_wv) = app.get_webview("gemini") {
        let _ = gemini_wv.eval(&format!(
            "if (window.__geminiSetModalBlur) window.__geminiSetModalBlur({});",
            open
        ));
    }

    theme::sync_layout(&app, &snapshot, false);
    let _ = app.emit("modal-state-changed", open);

    Ok(snapshot)
}

#[tauri::command]
pub fn get_system_theme(app: AppHandle) -> String {
    if let Some(window) = app.get_window("main") {
        if theme::is_window_dark(&window) {
            return "dark".to_string();
        }
        return "light".to_string();
    }
    "dark".to_string()
}

#[tauri::command]
pub fn win_minimize(app: AppHandle) -> Result<(), String> {
    if let Some(window) = app.get_window("main") {
        window.minimize().map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[tauri::command]
pub fn win_toggle_maximize(app: AppHandle) -> Result<bool, String> {
    if let Some(window) = app.get_window("main") {
        let currently_max = window.is_maximized().map_err(|e| e.to_string())?;
        if currently_max {
            window.unmaximize().map_err(|e| e.to_string())?;
        } else {
            window.maximize().map_err(|e| e.to_string())?;
        }
        return window.is_maximized().map_err(|e| e.to_string());
    }
    Ok(false)
}

#[tauri::command]
pub fn win_is_maximized(app: AppHandle) -> Result<bool, String> {
    if let Some(window) = app.get_window("main") {
        return window.is_maximized().map_err(|e| e.to_string());
    }
    Ok(false)
}

#[tauri::command]
pub fn win_close(
    app: AppHandle,
    settings_state: State<'_, SettingsState>,
    lifecycle: State<'_, AppLifecycleState>,
) -> Result<(), String> {
    let hide_on_close = settings_state
        .0
        .lock()
        .map(|s| s.hide_on_close)
        .unwrap_or(true);

    if hide_on_close {
        platform::hide_main_to_tray(&app);
        return Ok(());
    }

    window_state::flush_window_state(&app);
    lifecycle
        .quitting
        .store(true, std::sync::atomic::Ordering::Relaxed);
    if let Some(window) = app.get_window("main") {
        window.close().map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[tauri::command]
pub fn win_hide_to_tray(app: AppHandle) -> Result<(), String> {
    platform::hide_main_to_tray(&app);
    Ok(())
}

pub fn toggle_always_on_top_internal(app: &AppHandle) -> Result<bool, String> {
    let next = if let Some(lifecycle) = app.try_state::<AppLifecycleState>() {
        let prev = lifecycle
            .pinned
            .load(std::sync::atomic::Ordering::Relaxed);
        let next = !prev;
        lifecycle
            .pinned
            .store(next, std::sync::atomic::Ordering::Relaxed);
        next
    } else {
        false
    };

    if let Some(window) = app.get_window("main") {
        window.set_always_on_top(next).map_err(|e| e.to_string())?;
    }
    let _ = app.emit("window-pinned", next);
    Ok(next)
}

#[tauri::command]
pub fn win_toggle_always_on_top(app: AppHandle) -> Result<bool, String> {
    toggle_always_on_top_internal(&app)
}

#[tauri::command]
pub fn win_is_always_on_top(lifecycle: State<'_, AppLifecycleState>) -> bool {
    lifecycle.pinned.load(std::sync::atomic::Ordering::Relaxed)
}

#[tauri::command]
pub fn win_start_drag(app: AppHandle) -> Result<(), String> {
    if let Some(window) = app.get_window("main") {
        window.start_dragging().map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[tauri::command]
pub fn get_settings(state: State<'_, SettingsState>) -> AppSettings {
    state.0.lock().map(|g| g.clone()).unwrap_or_default()
}

#[tauri::command]
pub fn save_settings(
    app: AppHandle,
    settings_state: State<'_, SettingsState>,
    appearance_state: State<'_, SharedAppearance>,
    icon_preview_state: State<'_, IconPreviewState>,
    new_settings: AppSettings,
    sync_theme_to_gemini: Option<bool>,
) -> Result<AppSettings, String> {
    let mut new_settings = new_settings;
    new_settings.app_icon = icons::normalize_icon_id(&new_settings.app_icon).to_string();
    new_settings.perm_microphone = settings::normalize_permission(&new_settings.perm_microphone).to_string();
    new_settings.perm_camera = settings::normalize_permission(&new_settings.perm_camera).to_string();
    new_settings.perm_screen = settings::normalize_permission(&new_settings.perm_screen).to_string();
    new_settings.perm_clipboard = settings::normalize_permission(&new_settings.perm_clipboard).to_string();
    new_settings.perm_notifications = settings::normalize_permission(&new_settings.perm_notifications).to_string();
    new_settings.download_mode =
        settings::normalize_download_mode(&new_settings.download_mode, &new_settings.download_path)
            .to_string();
    new_settings.flat_opacity = new_settings.flat_opacity.clamp(0.0, 1.0);
    settings::normalize_developer_settings(&mut new_settings);
    settings::normalize_toolbar_and_apps(&mut new_settings);
    new_settings.save()?;
    let (prev_autostart, prev_shortcut, prev_icon) = {
        let mut guard = settings_state.0.lock().map_err(|e| e.to_string())?;
        let prev = (
            guard.autostart,
            guard.global_shortcut.clone(),
            guard.app_icon.clone(),
        );
        *guard = new_settings.clone();
        prev
    };

    if let Ok(mut last_preview) = icon_preview_state.0.lock() {
        *last_preview = new_settings.app_icon.clone();
    }

    if prev_autostart != new_settings.autostart {
        if let Err(e) = platform::set_autostart(new_settings.autostart) {
            eprintln!("[Gemini Desktop] set_autostart error: {e}");
        }
    }

    if prev_shortcut != new_settings.global_shortcut {
        if let Some(hm) = app.try_state::<HotkeyManager>() {
            hm.update(&new_settings.global_shortcut);
        }
    }

    if prev_icon != new_settings.app_icon {
        icons::apply_icon_and_shortcuts(&app, &new_settings.app_icon);
    }

    let snapshot = {
        let mut guard = appearance_state.lock().map_err(|e| e.to_string())?;
        guard.fancy_style = new_settings.fancy_style;
        guard.backdrop_mode = new_settings.backdrop_mode.clone();
        guard.flat_hex_color = new_settings.flat_hex_color.clone();
        guard.flat_opacity = new_settings.flat_opacity.clamp(0.0, 1.0);
        guard.theme_mode = new_settings.theme_mode.clone();
        guard.gradient_opacity = new_settings.gradient.contrast;
        guard.gradient_is_dark = new_settings.gradient.tone != "light";
        guard.clone()
    };

    if let Some(window) = app.get_window("main") {
        theme::apply_backdrop(&window, &snapshot);
    }
    theme::sync_layout(&app, &snapshot, true);

    if sync_theme_to_gemini.unwrap_or(false) {
        if let Some(gemini_wv) = app.get_webview("gemini") {
            let mode = serde_json::to_string(&new_settings.theme_mode).unwrap_or("\"system\"".to_string());
            let _ = gemini_wv.eval(&format!(
                "if (window.__geminiApplyTheme) window.__geminiApplyTheme({});",
                mode
            ));
        }
    }

    if let Some(gemini_wv) = app.get_webview("gemini") {
        let payload = serde_json::json!({
            "audioInputId": new_settings.audio_input_id,
            "audioInputLabel": new_settings.audio_input_label,
            "audioOutputId": new_settings.audio_output_id,
            "audioOutputLabel": new_settings.audio_output_label,
            "permScreen": new_settings.perm_screen,
        });
        let _ = gemini_wv.eval(&format!(
            "if (window.__geminiApplyAudioSettings) window.__geminiApplyAudioSettings({}); if (window.__geminiRefreshAudioDevices) window.__geminiRefreshAudioDevices();",
            payload
        ));
    }

    crate::sync_webview_profile_permissions(&app, &new_settings);
    platform::apply_devtools_enabled(&app, new_settings.devtools_enabled);

    let _ = app.emit("settings-updated", &new_settings);
    theme::notify_shell_repaint(&app);
    Ok(new_settings)
}

#[tauri::command]
pub fn preview_settings(
    app: AppHandle,
    appearance_state: State<'_, SharedAppearance>,
    icon_preview_state: State<'_, IconPreviewState>,
    preview_settings: AppSettings,
) -> Result<(), String> {
    let normalized_icon = icons::normalize_icon_id(&preview_settings.app_icon).to_string();
    let icon_changed = icon_preview_state
        .0
        .lock()
        .map(|mut last| {
            if *last != normalized_icon {
                *last = normalized_icon.clone();
                true
            } else {
                false
            }
        })
        .unwrap_or(false);

    if icon_changed {
        icons::apply_runtime_icon(&app, &normalized_icon);
    }
    let (snapshot, layout_changed, dwm_changed) = {
        let mut guard = appearance_state.lock().map_err(|e| e.to_string())?;
        let new_is_dark = preview_settings.gradient.tone != "light";
        let layout_changed = guard.fancy_style != preview_settings.fancy_style;
        let dwm_changed = guard.backdrop_mode != preview_settings.backdrop_mode
            || guard.theme_mode != preview_settings.theme_mode
            || guard.gradient_is_dark != new_is_dark
            || (guard.gradient_opacity - preview_settings.gradient.contrast).abs() > 0.01;

        guard.fancy_style = preview_settings.fancy_style;
        guard.backdrop_mode = preview_settings.backdrop_mode.clone();
        guard.flat_hex_color = preview_settings.flat_hex_color.clone();
        guard.flat_opacity = preview_settings.flat_opacity.clamp(0.0, 1.0);
        guard.theme_mode = preview_settings.theme_mode.clone();
        guard.gradient_opacity = preview_settings.gradient.contrast;
        guard.gradient_is_dark = new_is_dark;
        (guard.clone(), layout_changed, dwm_changed)
    };

    if dwm_changed {
        if let Some(window) = app.get_window("main") {
            theme::apply_backdrop(&window, &snapshot);
        }
    }
    if layout_changed {
        theme::sync_layout(&app, &snapshot, true);
    }

    let _ = app.emit("settings-preview", &preview_settings);
    theme::notify_shell_repaint(&app);
    Ok(())
}

#[tauri::command]
pub fn request_close_settings(app: AppHandle) -> Result<(), String> {
    let _ = app.emit_to("settings", "settings-close-requested", ());
    Ok(())
}

#[tauri::command]
pub fn report_audio_devices(
    app: AppHandle,
    state: State<'_, AudioDevicesState>,
    inputs: Vec<AudioDeviceInfo>,
    outputs: Vec<AudioDeviceInfo>,
) -> Result<(), String> {
    let cache = AudioDevicesCache { inputs, outputs };
    {
        let mut guard = state.0.lock().map_err(|e| e.to_string())?;
        *guard = cache.clone();
    }
    let _ = app.emit("audio-devices-updated", &cache);
    Ok(())
}

#[tauri::command]
pub fn get_audio_devices(
    app: AppHandle,
    state: State<'_, AudioDevicesState>,
) -> AudioDevicesCache {
    if let Some(gemini_wv) = app.get_webview("gemini") {
        let _ = gemini_wv.eval(
            "if (window.__geminiRefreshAudioDevices) window.__geminiRefreshAudioDevices();",
        );
    }

    let native = audio::enumerate_windows_audio_devices();
    let web = state.0.lock().map(|g| g.clone()).unwrap_or_default();

    let mut inputs = native.inputs;
    let mut outputs = native.outputs;

    for d in web.inputs {
        let exists = inputs
            .iter()
            .any(|n| n.id == d.id || n.label.eq_ignore_ascii_case(&d.label));
        if !exists {
            inputs.push(d);
        }
    }
    for d in web.outputs {
        let exists = outputs
            .iter()
            .any(|n| n.id == d.id || n.label.eq_ignore_ascii_case(&d.label));
        if !exists {
            outputs.push(d);
        }
    }

    AudioDevicesCache { inputs, outputs }
}

// --- Downloads commands ---

#[tauri::command]
pub fn get_downloads(app: AppHandle) -> DownloadsSummary {
    downloads::get_summary(&app)
}

static LAST_DOWNLOADS_BLUR_CLOSE: Mutex<Option<std::time::Instant>> = Mutex::new(None);

#[tauri::command]
pub fn toggle_downloads_popover(
    app: AppHandle,
    state: State<'_, SharedAppearance>,
    open: Option<bool>,
    from_blur: Option<bool>,
) -> Result<bool, String> {
    let is_blur_close = from_blur.unwrap_or(false) && open == Some(false);

    let (snapshot, next_open, changed, closed_menu) = {
        let mut guard = state.lock().map_err(|e| e.to_string())?;
        if guard.preview_open {
            let changed = guard.downloads_open;
            guard.downloads_open = false;
            (guard.clone(), false, changed, false)
        } else if is_blur_close {
            if guard.downloads_open {
                guard.downloads_open = false;
                if let Ok(mut ts) = LAST_DOWNLOADS_BLUR_CLOSE.lock() {
                    *ts = Some(std::time::Instant::now());
                }
                (guard.clone(), false, true, false)
            } else {
                (guard.clone(), false, false, false)
            }
        } else {
            let prev = guard.downloads_open;
            let requested_open = open.unwrap_or(!prev);
            // If user clicked the Download icon while the popover was open, blur closed it
            // milliseconds before this click event fired: keep it closed instead of reopening.
            let next = if open.is_none() && requested_open {
                let recently_closed_by_blur = LAST_DOWNLOADS_BLUR_CLOSE
                    .lock()
                    .ok()
                    .and_then(|mut ts| {
                        let recent = ts.is_some_and(|t| t.elapsed().as_millis() < 320);
                        if recent {
                            *ts = None;
                        }
                        Some(recent)
                    })
                    .unwrap_or(false);
                if recently_closed_by_blur {
                    false
                } else {
                    true
                }
            } else {
                requested_open
            };
            guard.downloads_open = next;
            let closed_menu = if next && !guard.toolbar_menu_kind.is_empty() {
                guard.toolbar_menu_kind.clear();
                true
            } else {
                false
            };
            (guard.clone(), next, next != prev, closed_menu)
        }
    };

    if closed_menu {
        perf_monitor::stop();
        let _ = app.emit(
            "toolbar-menu-changed",
            serde_json::json!({ "kind": "", "anchor_x": 0 }),
        );
    }

    if changed {
        theme::sync_layout(&app, &snapshot, false);
        if next_open {
            if let Some(downloads_wv) = app.get_webview("downloads") {
                let _ = downloads_wv.set_focus();
            }
        }
        let _ = app.emit("downloads-popover-changed", next_open);
    }
    Ok(next_open)
}

static LAST_TOOLBAR_MENU_BLUR_CLOSE: Mutex<Option<(String, std::time::Instant)>> = Mutex::new(None);

#[tauri::command]
pub fn toggle_toolbar_menu(
    app: AppHandle,
    state: State<'_, SharedAppearance>,
    kind: Option<String>,
    anchor_x: Option<i32>,
    open: Option<bool>,
    from_blur: Option<bool>,
) -> Result<String, String> {
    let is_blur_close = from_blur.unwrap_or(false) && open == Some(false);
    let requested_kind = kind.unwrap_or_default();

    let (snapshot, next_kind, next_anchor, changed, closed_dl, was_closed) = {
        let mut guard = state.lock().map_err(|e| e.to_string())?;
        if guard.preview_open {
            let changed = !guard.toolbar_menu_kind.is_empty();
            guard.toolbar_menu_kind.clear();
            (guard.clone(), String::new(), 0, changed, false, false)
        } else if is_blur_close {
            if !guard.toolbar_menu_kind.is_empty() {
                let prev_kind = guard.toolbar_menu_kind.clone();
                guard.toolbar_menu_kind.clear();
                if let Ok(mut ts) = LAST_TOOLBAR_MENU_BLUR_CLOSE.lock() {
                    *ts = Some((prev_kind, std::time::Instant::now()));
                }
                (guard.clone(), String::new(), 0, true, false, false)
            } else {
                (guard.clone(), String::new(), 0, false, false, false)
            }
        } else {
            let prev_kind = guard.toolbar_menu_kind.clone();
            let prev_anchor = guard.toolbar_menu_anchor_x;
            let next_kind = if open == Some(false) || requested_kind.is_empty() {
                String::new()
            } else if open == Some(true) {
                requested_kind.clone()
            } else if prev_kind == requested_kind {
                String::new()
            } else {
                let recently_closed_same = LAST_TOOLBAR_MENU_BLUR_CLOSE
                    .lock()
                    .ok()
                    .and_then(|mut ts| {
                        let recent = ts.as_ref().is_some_and(|(k, t)| {
                            k == &requested_kind && t.elapsed().as_millis() < 320
                        });
                        if recent {
                            *ts = None;
                        }
                        Some(recent)
                    })
                    .unwrap_or(false);
                if recently_closed_same {
                    String::new()
                } else {
                    requested_kind.clone()
                }
            };

            let next_anchor = if !next_kind.is_empty() {
                anchor_x.unwrap_or(prev_anchor)
            } else {
                0
            };

            let closed_dl = if !next_kind.is_empty() && guard.downloads_open {
                guard.downloads_open = false;
                true
            } else {
                false
            };

            let changed = prev_kind != next_kind || prev_anchor != next_anchor || closed_dl;
            let was_closed = prev_kind.is_empty();
            guard.toolbar_menu_kind = next_kind.clone();
            guard.toolbar_menu_anchor_x = next_anchor;
            (guard.clone(), next_kind, next_anchor, changed, closed_dl, was_closed)
        }
    };

    if closed_dl {
        let _ = app.emit("downloads-popover-changed", false);
    }

    if changed {
        if next_kind == "perf" {
            perf_monitor::start(&app);
        } else {
            perf_monitor::stop();
        }
        theme::sync_layout(&app, &snapshot, false);
        if !next_kind.is_empty() && was_closed {
            if let Some(menu_wv) = app.get_webview("toolbar_menu") {
                let _ = menu_wv.set_focus();
            }
        }
        let _ = app.emit(
            "toolbar-menu-changed",
            serde_json::json!({ "kind": next_kind, "anchor_x": next_anchor }),
        );
    }
    Ok(next_kind)
}

#[tauri::command]
pub fn get_perf_snapshot() -> PerfSnapshot {
    perf_monitor::sample_once()
}

#[tauri::command]
pub fn set_toolbar_menu_height(
    app: AppHandle,
    state: State<'_, SharedAppearance>,
    height: i32,
) {
    let clamped = height.clamp(48, 520);
    let snapshot = {
        let Ok(mut guard) = state.lock() else {
            return;
        };
        if (guard.toolbar_menu_height - clamped).abs() < 2 {
            return;
        }
        guard.toolbar_menu_height = clamped;
        if guard.toolbar_menu_kind.is_empty() {
            return;
        }
        guard.clone()
    };
    theme::sync_layout(&app, &snapshot, false);
}

#[tauri::command]
pub fn cancel_download(app: AppHandle, id: String) -> Result<(), String> {
    downloads::cancel_active_download(&app, &id)
}

#[tauri::command]
pub fn open_download_file(path: String) -> Result<(), String> {
    downloads::open_file(&path)
}

#[tauri::command]
pub fn show_download_in_folder(path: String) -> Result<(), String> {
    downloads::show_in_folder(&path)
}

#[tauri::command]
pub fn remove_download_item(app: AppHandle, id: String) {
    downloads::remove_item(&app, &id);
}

#[tauri::command]
pub fn clear_download_history(app: AppHandle) {
    downloads::clear_history(&app);
}

#[tauri::command]
pub fn get_default_download_dir() -> String {
    settings::default_download_dir()
}

#[tauri::command]
pub async fn pick_download_folder(initial_path: Option<String>) -> Result<Option<String>, String> {
    tauri::async_runtime::spawn_blocking(move || pick_folder_native(initial_path.as_deref()))
        .await
        .map_err(|e| e.to_string())
}

#[cfg(windows)]
fn pick_folder_native(initial_path: Option<&str>) -> Option<String> {
    use windows::Win32::Foundation::RPC_E_CHANGED_MODE;
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_INPROC_SERVER,
        COINIT_APARTMENTTHREADED,
    };
    use windows::Win32::UI::Shell::{
        FileOpenDialog, IFileOpenDialog, IShellItem, SHCreateItemFromParsingName,
        FOS_FORCEFILESYSTEM, FOS_PICKFOLDERS, SIGDN_FILESYSPATH,
    };
    use windows_core::PCWSTR;

    unsafe {
        let hr = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let should_uninit = hr.is_ok();
        if hr.is_err() && hr != RPC_E_CHANGED_MODE {
            return None;
        }

        let result = (|| -> Option<String> {
            let dialog: IFileOpenDialog =
                CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
            let mut opts = dialog.GetOptions().ok()?;
            opts |= FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM;
            let _ = dialog.SetOptions(opts);

            let title: Vec<u16> = "Seleziona cartella download"
                .encode_utf16()
                .chain(std::iter::once(0))
                .collect();
            let _ = dialog.SetTitle(PCWSTR::from_raw(title.as_ptr()));

            if let Some(dir) = initial_path.filter(|s| !s.trim().is_empty()) {
                let wide: Vec<u16> = dir
                    .trim()
                    .encode_utf16()
                    .chain(std::iter::once(0))
                    .collect();
                if let Ok(item) =
                    SHCreateItemFromParsingName::<_, _, IShellItem>(PCWSTR::from_raw(wide.as_ptr()), None)
                {
                    let _ = dialog.SetFolder(&item);
                }
            }

            if dialog.Show(None).is_err() {
                return None;
            }
            let item = dialog.GetResult().ok()?;
            let pwstr = item.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
            let chosen = pwstr.to_string().ok();
            CoTaskMemFree(Some(pwstr.0 as *const _));
            chosen
        })();

        if should_uninit {
            CoUninitialize();
        }
        result
    }
}

#[cfg(not(windows))]
fn pick_folder_native(_initial_path: Option<&str>) -> Option<String> {
    None
}

// --- Notifications & Permissions commands ---

#[tauri::command]
pub fn get_notifications(app: AppHandle) -> Vec<NotificationItem> {
    notifications::list_notifications(&app)
}

#[tauri::command]
pub fn dismiss_notification(app: AppHandle, id: String) {
    notifications::dismiss_notification(&app, &id);
}

#[tauri::command]
pub fn set_notifications_layout(
    app: AppHandle,
    state: State<'_, SharedAppearance>,
    visible: bool,
    height: u32,
    rects: Option<Vec<theme::BlurRect>>,
) -> Result<(), String> {
    let snapshot = {
        let mut guard = state.lock().map_err(|e| e.to_string())?;
        guard.notifications_visible = visible;
        guard.notifications_height = if visible { height } else { 0 };
        guard.notification_rects = if visible {
            rects.unwrap_or_default()
        } else {
            Vec::new()
        };
        guard.clone()
    };
    theme::sync_layout(&app, &snapshot, false);
    Ok(())
}

#[tauri::command]
pub fn resolve_permission_prompt(
    app: AppHandle,
    request_id: String,
    decision: String,
) -> Result<(), String> {
    notifications::resolve_permission(&app, &request_id, &decision)
}

#[tauri::command]
pub fn get_lifecycle_status(app: AppHandle) -> platform::LifecycleStatus {
    platform::get_lifecycle_status(&app)
}

#[tauri::command]
pub fn force_deep_freeze_now(app: AppHandle) {
    platform::force_deep_freeze_now(&app);
}

#[tauri::command]
pub fn trigger_test_notification(app: AppHandle) -> String {
    use crate::notifications::NotificationAction;
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let idx = (nanos % 7) as usize;
    let id = format!("test-{nanos}");

    let (kind_label, item) = match idx {
        0 => {
            let auto_dismiss_ms = notifications::configured_auto_dismiss_ms(&app, "info");
            (
                "download_progress",
                NotificationItem {
                    id,
                    kind: "download".to_string(),
                    title: "Download in corso".to_string(),
                    message: "report-gemini-2026.pdf · 64% (12.8 MB di 20.0 MB)".to_string(),
                    progress: Some(0.64),
                    indeterminate: false,
                    sticky: auto_dismiss_ms.is_none(),
                    auto_dismiss_ms,
                    actions: vec![NotificationAction {
                        id: "cancel_download".to_string(),
                        label: "Annulla".to_string(),
                        variant: "danger".to_string(),
                    }],
                    meta: serde_json::json!({ "state": "in_progress", "isTest": true }),
                },
            )
        }
        1 => {
            let auto_dismiss_ms =
                notifications::configured_auto_dismiss_ms(&app, "download_completed");
            (
                "download_completed",
                NotificationItem {
                    id,
                    kind: "download".to_string(),
                    title: "Download completato".to_string(),
                    message: "immagine-generata.png · 4.2 MB".to_string(),
                    progress: Some(1.0),
                    indeterminate: false,
                    sticky: auto_dismiss_ms.is_none(),
                    auto_dismiss_ms,
                    actions: vec![
                        NotificationAction {
                            id: "open_file".to_string(),
                            label: "Apri file".to_string(),
                            variant: "primary".to_string(),
                        },
                        NotificationAction {
                            id: "show_folder".to_string(),
                            label: "Mostra nella cartella".to_string(),
                            variant: "secondary".to_string(),
                        },
                    ],
                    meta: serde_json::json!({ "state": "completed", "isTest": true }),
                },
            )
        }
        2 => (
            "permission_mic",
            NotificationItem {
                id,
                kind: "permission".to_string(),
                title: "Accesso al microfono".to_string(),
                message: "Gemini chiede di utilizzare il microfono.".to_string(),
                progress: None,
                indeterminate: false,
                sticky: true,
                auto_dismiss_ms: None,
                actions: vec![
                    NotificationAction {
                        id: "allow_always".to_string(),
                        label: "Consenti sempre".to_string(),
                        variant: "primary".to_string(),
                    },
                    NotificationAction {
                        id: "allow_once".to_string(),
                        label: "Solo stavolta".to_string(),
                        variant: "secondary".to_string(),
                    },
                    NotificationAction {
                        id: "deny".to_string(),
                        label: "Nega".to_string(),
                        variant: "danger".to_string(),
                    },
                ],
                meta: serde_json::json!({ "permission": "microphone", "isTest": true }),
            },
        ),
        3 => (
            "permission_camera",
            NotificationItem {
                id,
                kind: "permission".to_string(),
                title: "Accesso alla fotocamera".to_string(),
                message: "Gemini chiede di utilizzare la fotocamera.".to_string(),
                progress: None,
                indeterminate: false,
                sticky: true,
                auto_dismiss_ms: None,
                actions: vec![
                    NotificationAction {
                        id: "allow_always".to_string(),
                        label: "Consenti sempre".to_string(),
                        variant: "primary".to_string(),
                    },
                    NotificationAction {
                        id: "allow_once".to_string(),
                        label: "Solo stavolta".to_string(),
                        variant: "secondary".to_string(),
                    },
                    NotificationAction {
                        id: "deny".to_string(),
                        label: "Nega".to_string(),
                        variant: "danger".to_string(),
                    },
                ],
                meta: serde_json::json!({ "permission": "camera", "isTest": true }),
            },
        ),
        4 => (
            "permission_screen",
            NotificationItem {
                id,
                kind: "permission".to_string(),
                title: "Condivisione schermo".to_string(),
                message: "Gemini chiede di condividere lo schermo.".to_string(),
                progress: None,
                indeterminate: false,
                sticky: true,
                auto_dismiss_ms: None,
                actions: vec![
                    NotificationAction {
                        id: "allow_always".to_string(),
                        label: "Consenti sempre".to_string(),
                        variant: "primary".to_string(),
                    },
                    NotificationAction {
                        id: "allow_once".to_string(),
                        label: "Solo stavolta".to_string(),
                        variant: "secondary".to_string(),
                    },
                    NotificationAction {
                        id: "deny".to_string(),
                        label: "Nega".to_string(),
                        variant: "danger".to_string(),
                    },
                ],
                meta: serde_json::json!({ "permission": "screen", "isTest": true }),
            },
        ),
        5 => {
            let auto_dismiss_ms = notifications::configured_auto_dismiss_ms(&app, "update");
            (
                "update",
                NotificationItem {
                    id,
                    kind: "update".to_string(),
                    title: "Aggiornamento disponibile".to_string(),
                    message: "È disponibile Gemini Desktop v0.2.0 su GitHub Releases.".to_string(),
                    progress: None,
                    indeterminate: false,
                    sticky: auto_dismiss_ms.is_none(),
                    auto_dismiss_ms,
                    actions: vec![
                        NotificationAction {
                            id: "update_now".to_string(),
                            label: "Aggiorna".to_string(),
                            variant: "primary".to_string(),
                        },
                        NotificationAction {
                            id: "update_later".to_string(),
                            label: "Più tardi".to_string(),
                            variant: "secondary".to_string(),
                        },
                    ],
                    meta: serde_json::json!({ "isTest": true }),
                },
            )
        }
        _ => {
            let auto_dismiss_ms = notifications::configured_auto_dismiss_ms(&app, "info");
            (
                "info",
                NotificationItem {
                    id,
                    kind: "info".to_string(),
                    title: "Notifica di sistema".to_string(),
                    message: "Esempio di avviso informativo integrato in Gemini Desktop.".to_string(),
                    progress: None,
                    indeterminate: false,
                    sticky: auto_dismiss_ms.is_none(),
                    auto_dismiss_ms,
                    actions: Vec::new(),
                    meta: serde_json::json!({ "isTest": true }),
                },
            )
        }
    };

    notifications::upsert_notification(&app, item);
    kind_label.to_string()
}

#[tauri::command]
pub async fn request_screen_permission(app: AppHandle) -> Result<bool, String> {
    let current_state = app
        .try_state::<SettingsState>()
        .and_then(|st| st.0.lock().ok().map(|s| s.perm_screen.clone()))
        .unwrap_or_else(|| "ask".to_string());

    match current_state.as_str() {
        "allow" => return Ok(true),
        "deny" => return Ok(false),
        _ => {}
    }

    let (tx, rx) = std::sync::mpsc::channel();
    let req_id = format!(
        "scr-{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    );
    notifications::register_screen_permission(&app, req_id, tx);

    tauri::async_runtime::spawn_blocking(move || {
        rx.recv_timeout(std::time::Duration::from_secs(120))
            .unwrap_or(false)
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn sync_gemini_theme(
    app: AppHandle,
    settings_state: State<'_, SettingsState>,
    appearance_state: State<'_, SharedAppearance>,
    gemini_theme: String,
) -> Result<(), String> {
    let normalized = match gemini_theme.as_str() {
        "light" | "dark" | "system" => gemini_theme,
        _ => return Ok(()),
    };

    let updated = {
        let mut guard = settings_state.0.lock().map_err(|e| e.to_string())?;
        if guard.theme_mode == normalized {
            return Ok(());
        }
        guard.theme_mode = normalized.clone();
        guard.save()?;
        guard.clone()
    };

    let snapshot = {
        let mut guard = appearance_state.lock().map_err(|e| e.to_string())?;
        guard.theme_mode = normalized;
        guard.clone()
    };

    if let Some(window) = app.get_window("main") {
        theme::apply_backdrop(&window, &snapshot);
    }

    let _ = app.emit("settings-updated", &updated);
    Ok(())
}

pub const PHONE_VIEW_WIDTH_LOGICAL: f64 = 412.0;
pub const PHONE_VIEW_HEIGHT_LOGICAL: f64 = 820.0;
/// Material Design 3 / Gemini Web desktop-to-compact breakpoint (~960px viewport: sidebar collapses to drawer/hamburger).
/// Phone preset (412px logical -> ~396px viewport in Fancy style) sits well below the ~600px pure mobile breakpoint.
pub const VIEW_MODE_BREAKPOINT_LOGICAL: f64 = 960.0;

#[derive(Debug, Default)]
pub struct SavedPcWindowState {
    pub is_phone_mode: bool,
    pub last_emitted_mode: String,
    pub prev_maximized: bool,
    pub prev_pos: Option<(i32, i32)>,
    pub prev_size: Option<(u32, u32)>,
}

pub struct ViewModeState(pub Mutex<SavedPcWindowState>);

impl Default for ViewModeState {
    fn default() -> Self {
        Self(Mutex::new(SavedPcWindowState {
            is_phone_mode: false,
            last_emitted_mode: "pc".to_string(),
            prev_maximized: false,
            prev_pos: None,
            prev_size: None,
        }))
    }
}

pub fn compute_view_mode_for_width(logical_w: f64, is_max: bool, fancy_style: bool) -> &'static str {
    if is_max {
        return "pc";
    }
    let pad = if fancy_style { 16.0 } else { 0.0 };
    let gemini_viewport_w = (logical_w - pad).max(0.0);
    if gemini_viewport_w < VIEW_MODE_BREAKPOINT_LOGICAL {
        "phone"
    } else {
        "pc"
    }
}

pub fn compute_view_mode(app: &AppHandle, window: &tauri::Window) -> &'static str {
    let is_max = window.is_maximized().unwrap_or(false);
    if is_max {
        return "pc";
    }
    let fancy_style = app
        .try_state::<SharedAppearance>()
        .and_then(|s| s.lock().ok().map(|g| g.fancy_style))
        .unwrap_or(true);
    let scale = window.scale_factor().unwrap_or(1.0);
    if let Ok(phys) = window.inner_size() {
        let logical_w = (phys.width as f64) / scale;
        return compute_view_mode_for_width(logical_w, is_max, fancy_style);
    }
    "pc"
}

#[tauri::command]
pub fn get_view_mode(app: AppHandle) -> String {
    if let Some(window) = app.get_window("main") {
        return compute_view_mode(&app, &window).to_string();
    }
    "pc".to_string()
}

#[tauri::command]
pub fn set_view_mode(
    app: AppHandle,
    view_state: State<'_, ViewModeState>,
    mode: String,
) -> Result<String, String> {
    let Some(window) = app.get_window("main") else {
        return Err("Finestra principale non trovata".to_string());
    };

    let target = if mode == "phone" { "phone" } else { "pc" };
    let scale = window.scale_factor().unwrap_or(1.0);

    if target == "phone" {
        let is_max = window.is_maximized().unwrap_or(false);
        let cur_pos = window.outer_position().ok().map(|p| (p.x, p.y));
        let cur_size = window.inner_size().ok().map(|s| (s.width, s.height));

        {
            let mut guard = view_state.0.lock().map_err(|e| e.to_string())?;
            if !guard.is_phone_mode {
                guard.prev_maximized = is_max;
                if !is_max {
                    guard.prev_pos = cur_pos;
                    guard.prev_size = cur_size;
                }
                guard.is_phone_mode = true;
            }
            guard.last_emitted_mode = "phone".to_string();
        }

        if is_max {
            let _ = window.unmaximize();
        }

        let monitor = window
            .current_monitor()
            .ok()
            .flatten()
            .or_else(|| window.primary_monitor().ok().flatten());

        let (mon_x, mon_y, mon_w, mon_h) = if let Some(ref m) = monitor {
            let pos = m.position();
            let sz = m.size();
            (pos.x, pos.y, sz.width as i32, sz.height as i32)
        } else {
            (0, 0, (1920.0 * scale) as i32, (1080.0 * scale) as i32)
        };

        let mon_logical_h = (mon_h as f64) / scale;
        let phone_logical_h = PHONE_VIEW_HEIGHT_LOGICAL
            .min((mon_logical_h - 48.0).max(560.0));
        let phone_phys_w = (PHONE_VIEW_WIDTH_LOGICAL * scale).round() as i32;
        let phone_phys_h = (phone_logical_h * scale).round() as i32;

        // Keep top-left corner, clamping inside the current monitor bounds
        let (orig_x, orig_y) = window
            .outer_position()
            .ok()
            .map(|p| (p.x, p.y))
            .or(cur_pos)
            .unwrap_or((mon_x + 40, mon_y + 40));

        let max_x = (mon_x + mon_w - phone_phys_w).max(mon_x);
        let max_y = (mon_y + mon_h - phone_phys_h - (40.0 * scale).round() as i32).max(mon_y);
        let clamped_x = orig_x.clamp(mon_x, max_x);
        let clamped_y = orig_y.clamp(mon_y, max_y);

        let _ = window.set_size(tauri::Size::Logical(tauri::LogicalSize::new(
            PHONE_VIEW_WIDTH_LOGICAL,
            phone_logical_h,
        )));
        let _ = window.set_position(tauri::Position::Physical(tauri::PhysicalPosition::new(
            clamped_x, clamped_y,
        )));

        let _ = app.emit("view-mode-changed", "phone");
        Ok("phone".to_string())
    } else {
        let (prev_max, prev_pos, prev_size) = {
            let mut guard = view_state.0.lock().map_err(|e| e.to_string())?;
            let saved = (guard.prev_maximized, guard.prev_pos, guard.prev_size);
            guard.is_phone_mode = false;
            guard.last_emitted_mode = "pc".to_string();
            saved
        };

        if let Some((w, h)) = prev_size {
            let _ = window.set_size(tauri::Size::Physical(tauri::PhysicalSize::new(w, h)));
            if let Some((x, y)) = prev_pos {
                let _ = window.set_position(tauri::Position::Physical(tauri::PhysicalPosition::new(x, y)));
            }
        } else if !prev_max {
            let _ = window.set_size(tauri::Size::Logical(tauri::LogicalSize::new(1280.0, 820.0)));
        }

        if prev_max {
            let _ = window.maximize();
        }

        let _ = app.emit("view-mode-changed", "pc");
        Ok("pc".to_string())
    }
}

#[cfg(windows)]
fn spawn_detached_no_window(exe_path: &std::path::Path) -> bool {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    const DETACHED_PROCESS: u32 = 0x0000_0008;
    std::process::Command::new(exe_path)
        .creation_flags(CREATE_NO_WINDOW | DETACHED_PROCESS)
        .spawn()
        .is_ok()
}

#[cfg(windows)]
fn find_antigravity_exe() -> Option<std::path::PathBuf> {
    use std::path::PathBuf;

    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        let base = PathBuf::from(local);
        candidates.push(base.join("Programs").join("Antigravity").join("Antigravity.exe"));
        candidates.push(base.join("Antigravity").join("Antigravity.exe"));
    }
    if let Ok(pf) = std::env::var("ProgramFiles") {
        candidates.push(PathBuf::from(pf).join("Antigravity").join("Antigravity.exe"));
    }
    if let Ok(pf86) = std::env::var("ProgramFiles(x86)") {
        candidates.push(PathBuf::from(pf86).join("Antigravity").join("Antigravity.exe"));
    }

    for c in candidates {
        if c.is_file() {
            return Some(c);
        }
    }

    if let Ok(path_env) = std::env::var("PATH") {
        for dir in std::env::split_paths(&path_env) {
            let exe = dir.join("Antigravity.exe");
            if exe.is_file() {
                return Some(exe);
            }
            let lower = dir.join("antigravity.exe");
            if lower.is_file() {
                return Some(lower);
            }
        }
    }

    None
}

#[cfg(windows)]
fn try_launch_antigravity_uri() -> bool {
    use windows::core::w;
    use windows::Win32::System::Registry::{RegCloseKey, RegOpenKeyExW, HKEY, HKEY_CLASSES_ROOT, KEY_READ};
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    unsafe {
        let mut hkey = HKEY::default();
        if RegOpenKeyExW(HKEY_CLASSES_ROOT, w!("antigravity"), Some(0), KEY_READ, &mut hkey).is_ok() {
            let _ = RegCloseKey(hkey);
            let res = ShellExecuteW(
                None,
                w!("open"),
                w!("antigravity://"),
                None,
                None,
                SW_SHOWNORMAL,
            );
            return (res.0 as isize) > 32;
        }
    }
    false
}

#[tauri::command]
pub fn launch_antigravity(app: AppHandle) -> bool {
    #[cfg(windows)]
    {
        if let Some(exe) = find_antigravity_exe() {
            if spawn_detached_no_window(&exe) {
                return true;
            }
        }
        if try_launch_antigravity_uri() {
            return true;
        }
    }

    let auto_dismiss_ms = notifications::configured_auto_dismiss_ms(&app, "info");
    notifications::upsert_notification(
        &app,
        NotificationItem {
            id: "antigravity-not-found".to_string(),
            kind: "info".to_string(),
            title: "Antigravity non trovata".to_string(),
            message: "L'applicazione Antigravity non risulta installata su questo PC.".to_string(),
            progress: None,
            indeterminate: false,
            sticky: auto_dismiss_ms.is_none(),
            auto_dismiss_ms,
            actions: Vec::new(),
            meta: serde_json::Value::Null,
        },
    );
    false
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PickedExternalApp {
    pub name: String,
    pub path: String,
    pub icon_data_url: Option<String>,
}

#[cfg(windows)]
fn pick_external_app_native() -> Option<String> {
    use windows::Win32::Foundation::RPC_E_CHANGED_MODE;
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_INPROC_SERVER,
        COINIT_APARTMENTTHREADED,
    };
    use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
    use windows::Win32::UI::Shell::{
        FileOpenDialog, IFileOpenDialog, FOS_FILEMUSTEXIST, FOS_FORCEFILESYSTEM,
        FOS_NODEREFERENCELINKS, SIGDN_FILESYSPATH,
    };
    use windows_core::{w, PCWSTR};

    unsafe {
        let hr = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let should_uninit = hr.is_ok();
        if hr.is_err() && hr != RPC_E_CHANGED_MODE {
            return None;
        }

        let result = (|| -> Option<String> {
            let dialog: IFileOpenDialog =
                CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
            let mut opts = dialog.GetOptions().ok()?;
            // Keep .lnk shortcuts intact instead of dereferencing so we can launch them via ShellExecuteW
            opts |= FOS_FORCEFILESYSTEM | FOS_FILEMUSTEXIST | FOS_NODEREFERENCELINKS;
            let _ = dialog.SetOptions(opts);

            let filters = [
                COMDLG_FILTERSPEC {
                    pszName: w!("Applicazioni (*.exe;*.lnk)"),
                    pszSpec: w!("*.exe;*.lnk"),
                },
                COMDLG_FILTERSPEC {
                    pszName: w!("Tutti i file (*.*)"),
                    pszSpec: w!("*.*"),
                },
            ];
            let _ = dialog.SetFileTypes(&filters);
            let _ = dialog.SetFileTypeIndex(1);

            let title: Vec<u16> = "Seleziona applicazione"
                .encode_utf16()
                .chain(std::iter::once(0))
                .collect();
            let _ = dialog.SetTitle(PCWSTR::from_raw(title.as_ptr()));

            if dialog.Show(None).is_err() {
                return None;
            }
            let item = dialog.GetResult().ok()?;
            let pwstr = item.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
            let chosen = pwstr.to_string().ok();
            CoTaskMemFree(Some(pwstr.0 as *const _));
            chosen
        })();

        if should_uninit {
            CoUninitialize();
        }
        result
    }
}

#[cfg(not(windows))]
fn pick_external_app_native() -> Option<String> {
    None
}

#[tauri::command]
pub fn pick_external_app() -> Option<PickedExternalApp> {
    let path = pick_external_app_native()?;
    let name = std::path::Path::new(&path)
        .file_stem()
        .and_then(|s| s.to_str())
        .map(|s| s.to_string())
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "App".to_string());
    let icon_data_url = app_icons::extract_file_icon_data_url(&path);
    Some(PickedExternalApp {
        name,
        path,
        icon_data_url,
    })
}

#[cfg(windows)]
fn shell_open_path(target: &std::path::Path) -> bool {
    use windows::core::w;
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    use windows_core::PCWSTR;

    let wide: Vec<u16> = target
        .to_string_lossy()
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    unsafe {
        let res = ShellExecuteW(
            None,
            w!("open"),
            PCWSTR::from_raw(wide.as_ptr()),
            None,
            None,
            SW_SHOWNORMAL,
        );
        (res.0 as isize) > 32
    }
}

#[tauri::command]
pub fn launch_external_app(
    app: AppHandle,
    id: String,
    path: Option<String>,
    name: Option<String>,
) -> bool {
    if id == "antigravity" {
        return launch_antigravity(app);
    }

    let display_name = name
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "App".to_string());
    let target_str = path.unwrap_or_default();
    let target = std::path::Path::new(target_str.trim());

    #[cfg(windows)]
    {
        if target.exists() {
            let is_exe = target
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| e.eq_ignore_ascii_case("exe"));
            if is_exe && spawn_detached_no_window(target) {
                return true;
            }
            if shell_open_path(target) {
                return true;
            }
        }
    }

    let auto_dismiss_ms = notifications::configured_auto_dismiss_ms(&app, "info");
    notifications::upsert_notification(
        &app,
        NotificationItem {
            id: format!("ext-app-fail-{}", id),
            kind: "info".to_string(),
            title: "App non trovata".to_string(),
            message: format!("Impossibile avviare \"{}\". Verifica il percorso.", display_name),
            progress: None,
            indeterminate: false,
            sticky: auto_dismiss_ms.is_none(),
            auto_dismiss_ms,
            actions: Vec::new(),
            meta: serde_json::Value::Null,
        },
    );
    false
}

#[tauri::command]
pub async fn check_for_updates(app: AppHandle) -> Result<serde_json::Value, String> {
    use tauri_plugin_updater::UpdaterExt;

    let current_version = app.package_info().version.to_string();
    let updater = app.updater().map_err(|e| format!("Updater non disponibile: {}", e))?;
    let update = updater
        .check()
        .await
        .map_err(|e| format!("Impossibile verificare gli aggiornamenti: {}", e))?;

    if let Some(update) = update {
        let new_version = update.version.clone();
        let body = update.body.clone().unwrap_or_default();
        let auto_dismiss_ms = notifications::configured_auto_dismiss_ms(&app, "update");
        notifications::upsert_notification(
            &app,
            NotificationItem {
                id: "app-update-available".to_string(),
                kind: "update".to_string(),
                title: "Aggiornamento disponibile".to_string(),
                message: format!(
                    "È disponibile Gemini Desktop v{} (attuale v{}).",
                    new_version, current_version
                ),
                progress: None,
                indeterminate: false,
                sticky: auto_dismiss_ms.is_none(),
                auto_dismiss_ms,
                actions: vec![
                    notifications::NotificationAction {
                        id: "install_update".to_string(),
                        label: "Aggiorna ora".to_string(),
                        variant: "primary".to_string(),
                    },
                    notifications::NotificationAction {
                        id: "dismiss_update".to_string(),
                        label: "Più tardi".to_string(),
                        variant: "secondary".to_string(),
                    },
                ],
                meta: serde_json::json!({
                    "version": new_version,
                    "currentVersion": current_version,
                }),
            },
        );
        return Ok(serde_json::json!({
            "available": true,
            "version": update.version,
            "current_version": current_version,
            "body": body,
        }));
    }

    Ok(serde_json::json!({
        "available": false,
        "current_version": current_version,
    }))
}

#[tauri::command]
pub async fn install_update(app: AppHandle) -> Result<(), String> {
    use tauri_plugin_updater::UpdaterExt;

    let updater = app.updater().map_err(|e| format!("Updater non disponibile: {}", e))?;
    let Some(update) = updater
        .check()
        .await
        .map_err(|e| format!("Impossibile verificare l'aggiornamento: {}", e))?
    else {
        return Err("Nessun aggiornamento disponibile.".to_string());
    };

    let target_version = update.version.clone();
    notifications::upsert_notification(
        &app,
        NotificationItem {
            id: "app-update-available".to_string(),
            kind: "update".to_string(),
            title: "Download aggiornamento…".to_string(),
            message: format!("Scaricamento e installazione di v{} in corso.", target_version),
            progress: None,
            indeterminate: true,
            sticky: true,
            auto_dismiss_ms: None,
            actions: Vec::new(),
            meta: serde_json::json!({ "version": target_version }),
        },
    );

    if let Err(err) = update.download_and_install(|_chunk, _total| {}, || {}).await {
        let auto_dismiss_ms = notifications::configured_auto_dismiss_ms(&app, "info");
        notifications::upsert_notification(
            &app,
            NotificationItem {
                id: "app-update-available".to_string(),
                kind: "info".to_string(),
                title: "Errore aggiornamento".to_string(),
                message: format!("Impossibile completare l'aggiornamento: {}", err),
                progress: None,
                indeterminate: false,
                sticky: auto_dismiss_ms.is_none(),
                auto_dismiss_ms,
                actions: Vec::new(),
                meta: serde_json::Value::Null,
            },
        );
        return Err(err.to_string());
    }

    app.restart();
}
