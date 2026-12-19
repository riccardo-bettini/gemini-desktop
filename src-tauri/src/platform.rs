use serde::Serialize;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};

use crate::commands::SharedAppearance;
use crate::downloads;
use crate::perf_monitor;
use crate::settings;
use crate::theme;
use crate::window_state;

#[derive(Default)]
pub struct AppLifecycleState {
    pub quitting: AtomicBool,
    pub pinned: AtomicBool,
    pub suspended: AtomicBool,
    pub network_blocked: AtomicBool,
    pub deep_frozen: AtomicBool,
    pub freeze_gen: AtomicU64,
    pub net_block_gen: AtomicU64,
}

#[derive(Debug, Clone, Serialize)]
pub struct LifecycleStatus {
    pub state: String, // "active" | "suspended" | "network_blocked" | "deep_frozen"
    pub network_blocked: bool,
    pub active_downloads: usize,
}

pub fn debug_log(app: &AppHandle, msg: &str) {
    let enabled = app
        .try_state::<settings::SettingsState>()
        .and_then(|s| s.0.lock().ok().map(|g| g.debug_logging))
        .unwrap_or(false);
    if enabled {
        eprintln!("[Gemini Desktop][DEV] {msg}");
    }
}

pub fn get_lifecycle_status(app: &AppHandle) -> LifecycleStatus {
    let (deep_frozen, network_blocked, suspended) = app
        .try_state::<AppLifecycleState>()
        .map(|s| {
            (
                s.deep_frozen.load(Ordering::SeqCst),
                s.network_blocked.load(Ordering::SeqCst),
                s.suspended.load(Ordering::SeqCst),
            )
        })
        .unwrap_or((false, false, false));

    let state = if deep_frozen {
        "deep_frozen"
    } else if network_blocked {
        "network_blocked"
    } else if suspended {
        "suspended"
    } else {
        "active"
    };

    LifecycleStatus {
        state: state.to_string(),
        network_blocked,
        active_downloads: downloads::get_summary(app).active_count,
    }
}

fn emit_lifecycle_status(app: &AppHandle) {
    let status = get_lifecycle_status(app);
    let _ = app.emit("lifecycle-status-changed", &status);
}

pub fn apply_devtools_enabled(app: &AppHandle, enabled: bool) {
    #[cfg(windows)]
    {
        if let Some(gemini_wv) = app.get_webview("gemini") {
            let _ = gemini_wv.with_webview(move |platform_wv| unsafe {
                if let Ok(core) = platform_wv.controller().CoreWebView2() {
                    if let Ok(settings) = core.Settings() {
                        let _ = settings.SetAreDevToolsEnabled(enabled);
                    }
                }
            });
        }
    }
    #[cfg(not(windows))]
    {
        let _ = (app, enabled);
    }
}

fn set_network_blocked(app: &AppHandle, blocked: bool) {
    let prev = app
        .try_state::<AppLifecycleState>()
        .map(|s| s.network_blocked.swap(blocked, Ordering::SeqCst))
        .unwrap_or(false);
    if prev != blocked {
        debug_log(
            app,
            if blocked {
                "Rete tray bloccata su webview gemini"
            } else {
                "Rete tray sbloccata su webview gemini"
            },
        );
        emit_lifecycle_status(app);
    }
}

#[cfg(windows)]
fn trim_child_working_sets() {
    use std::collections::{HashMap, HashSet, VecDeque};
    use std::mem::size_of;
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
        TH32CS_SNAPPROCESS,
    };
    use windows::Win32::System::Threading::{
        GetCurrentProcessId, OpenProcess, SetProcessWorkingSetSize,
        PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SET_QUOTA,
    };

    unsafe {
        let root_pid = GetCurrentProcessId();
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
            return;
        };
        let mut children: HashMap<u32, Vec<u32>> = HashMap::new();
        let mut entry = PROCESSENTRY32W {
            dwSize: size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        if Process32FirstW(snap, &mut entry).is_ok() {
            loop {
                children
                    .entry(entry.th32ParentProcessID)
                    .or_default()
                    .push(entry.th32ProcessID);
                if Process32NextW(snap, &mut entry).is_err() {
                    break;
                }
            }
        }
        let _ = CloseHandle(snap);

        let mut seen = HashSet::new();
        let mut queue = VecDeque::new();
        seen.insert(root_pid);
        queue.push_back(root_pid);

        while let Some(pid) = queue.pop_front() {
            if let Some(kids) = children.get(&pid) {
                for &kid in kids {
                    if seen.insert(kid) {
                        queue.push_back(kid);
                        if let Ok(handle) = OpenProcess(
                            PROCESS_SET_QUOTA | PROCESS_QUERY_LIMITED_INFORMATION,
                            false,
                            kid,
                        ) {
                            let _ = SetProcessWorkingSetSize(handle, usize::MAX, usize::MAX);
                            let _ = CloseHandle(handle);
                        }
                    }
                }
            }
        }
    }
}

fn trim_process_working_set(app: &AppHandle, aggressive: bool) {
    #[cfg(windows)]
    unsafe {
        use windows::Win32::System::Threading::{GetCurrentProcess, SetProcessWorkingSetSize};
        let _ = SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
        if aggressive {
            trim_child_working_sets();
        }
    }
    debug_log(
        app,
        if aggressive {
            "Trim RAM aggressivo eseguito (processo nativo + figli WebView2)"
        } else {
            "Trim RAM base eseguito (solo processo nativo)"
        },
    );
}

#[cfg(windows)]
fn suspend_gemini_webview(app: &AppHandle, aggressive_trim: bool) {
    use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2_3;
    use webview2_com::TrySuspendCompletedHandler;
    use windows_core::Interface;

    let already_suspended = app
        .try_state::<AppLifecycleState>()
        .map(|s| s.suspended.swap(true, Ordering::SeqCst))
        .unwrap_or(false);
    if already_suspended {
        return;
    }

    debug_log(app, "Avvio TrySuspend su webview gemini");
    emit_lifecycle_status(app);

    if let Some(gemini_wv) = app.get_webview("gemini") {
        let app_for_cb = app.clone();
        let _ = gemini_wv.with_webview(move |platform_wv| unsafe {
            let Ok(core) = platform_wv.controller().CoreWebView2() else {
                return;
            };
            let Ok(wv3) = core.cast::<ICoreWebView2_3>() else {
                return;
            };
            let handler = TrySuspendCompletedHandler::create(Box::new(move |res, is_ok| {
                let succeeded = res.is_ok() && is_ok;
                if !succeeded {
                    if let Some(st) = app_for_cb.try_state::<AppLifecycleState>() {
                        st.suspended.store(false, Ordering::SeqCst);
                    }
                    debug_log(&app_for_cb, "TrySuspend fallito o annullato da WebView2");
                    emit_lifecycle_status(&app_for_cb);
                } else {
                    debug_log(&app_for_cb, "TrySuspend completato");
                    trim_process_working_set(&app_for_cb, aggressive_trim);
                }
                Ok(())
            }));
            let _ = wv3.TrySuspend(&handler);
        });
    }
}

#[cfg(not(windows))]
fn suspend_gemini_webview(_app: &AppHandle, _aggressive_trim: bool) {}

#[cfg(windows)]
fn resume_gemini_webview(app: &AppHandle) {
    use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2_3;
    use windows_core::Interface;

    let was_suspended = app
        .try_state::<AppLifecycleState>()
        .map(|s| s.suspended.swap(false, Ordering::SeqCst))
        .unwrap_or(false);

    if let Some(gemini_wv) = app.get_webview("gemini") {
        let _ = gemini_wv.with_webview(|platform_wv| unsafe {
            if let Ok(core) = platform_wv.controller().CoreWebView2() {
                if let Ok(wv3) = core.cast::<ICoreWebView2_3>() {
                    let _ = wv3.Resume();
                }
            }
        });
    }

    if was_suspended {
        debug_log(app, "Resume webview gemini completato");
        emit_lifecycle_status(app);
    }
}

#[cfg(not(windows))]
fn resume_gemini_webview(_app: &AppHandle) {}

fn cancel_tray_timers(app: &AppHandle) {
    if let Some(st) = app.try_state::<AppLifecycleState>() {
        st.freeze_gen.fetch_add(1, Ordering::SeqCst);
        st.net_block_gen.fetch_add(1, Ordering::SeqCst);
    }
}

fn enter_deep_freeze(app: &AppHandle, force: bool) {
    let is_quitting = app
        .try_state::<AppLifecycleState>()
        .map(|s| s.quitting.load(Ordering::SeqCst))
        .unwrap_or(false);
    if is_quitting {
        return;
    }

    let (respect_dl, aggressive_trim) = app
        .try_state::<settings::SettingsState>()
        .and_then(|s| {
            s.0.lock()
                .ok()
                .map(|g| (g.respect_active_downloads, g.aggressive_ram_trim))
        })
        .unwrap_or((true, true));

    if !force {
        if let Some(win) = app.get_window("main") {
            if win.is_visible().unwrap_or(false) {
                return;
            }
        }
        if respect_dl && downloads::get_summary(app).active_count > 0 {
            debug_log(app, "Freeze profondo saltato: download attivi");
            return;
        }
    }

    perf_monitor::stop();
    cancel_tray_timers(app);
    debug_log(app, "Entrata in freeze profondo: scaricamento webview secondarie e gemini");

    // Unload Gemini and secondary WebView2 instances so only the native process + tray + shell remain
    for label in ["gemini", "settings", "downloads", "toolbar_menu", "notifications"] {
        if let Some(wv) = app.get_webview(label) {
            let _ = wv.close();
        }
    }

    if let Some(st) = app.try_state::<AppLifecycleState>() {
        st.deep_frozen.store(true, Ordering::SeqCst);
        st.suspended.store(false, Ordering::SeqCst);
        st.network_blocked.store(false, Ordering::SeqCst);
    }

    trim_process_working_set(app, aggressive_trim);
    emit_lifecycle_status(app);
}

fn wake_from_deep_freeze_if_needed(app: &AppHandle) {
    set_network_blocked(app, false);

    let needs_recreate = app
        .try_state::<AppLifecycleState>()
        .map(|s| s.deep_frozen.load(Ordering::SeqCst))
        .unwrap_or(false)
        || app.get_webview("gemini").is_none();

    if !needs_recreate {
        resume_gemini_webview(app);
        return;
    }

    let Some(window) = app.get_window("main") else {
        return;
    };
    let Ok(app_local) = app.path().app_local_data_dir() else {
        return;
    };
    let webview_dir = app_local.join("WebView2");
    let _ = std::fs::create_dir_all(&webview_dir);

    let snapshot = app
        .try_state::<SharedAppearance>()
        .and_then(|st| st.lock().ok().map(|g| g.clone()))
        .unwrap_or_default();

    let scale = window.scale_factor().unwrap_or(1.0);
    let phys = window.inner_size().unwrap_or_default();
    let logical_w = (phys.width as f64 / scale).max(412.0);
    let logical_h = (phys.height as f64 / scale).max(600.0);

    debug_log(app, "Risveglio da freeze profondo: ricreazione webview");

    if app.get_webview("gemini").is_none() {
        let _ = crate::attach_gemini_webview(
            app,
            &window,
            &webview_dir,
            snapshot.fancy_style,
            logical_w,
            logical_h,
        );
    }

    let _ = crate::attach_secondary_webviews(app, &window, &webview_dir, logical_w, logical_h, 36.0);

    if let Some(st) = app.try_state::<AppLifecycleState>() {
        st.deep_frozen.store(false, Ordering::SeqCst);
        st.suspended.store(false, Ordering::SeqCst);
    }

    theme::sync_layout(app, &snapshot, false);
    emit_lifecycle_status(app);
}

fn schedule_network_block_timer(app: &AppHandle, delay_secs: u32, respect_dl: bool) {
    if delay_secs == 0 {
        if respect_dl && downloads::get_summary(app).active_count > 0 {
            debug_log(app, "Blocco rete immediato saltato: download attivi");
            return;
        }
        set_network_blocked(app, true);
        return;
    }

    let my_gen = app
        .try_state::<AppLifecycleState>()
        .map(|s| s.net_block_gen.fetch_add(1, Ordering::SeqCst) + 1)
        .unwrap_or(0);
    if my_gen == 0 {
        return;
    }

    debug_log(app, &format!("Timer blocco rete avviato: {delay_secs}s"));
    let app_handle = app.clone();
    std::thread::spawn(move || {
        for _ in 0..delay_secs {
            std::thread::sleep(Duration::from_secs(1));
            let still_valid = app_handle
                .try_state::<AppLifecycleState>()
                .map(|s| {
                    s.net_block_gen.load(Ordering::SeqCst) == my_gen
                        && !s.quitting.load(Ordering::SeqCst)
                })
                .unwrap_or(false);
            if !still_valid {
                return;
            }
        }

        let app_for_main = app_handle.clone();
        let _ = app_handle.run_on_main_thread(move || {
            let still_valid = app_for_main
                .try_state::<AppLifecycleState>()
                .map(|s| {
                    s.net_block_gen.load(Ordering::SeqCst) == my_gen
                        && !s.quitting.load(Ordering::SeqCst)
                        && !s.deep_frozen.load(Ordering::SeqCst)
                })
                .unwrap_or(false);
            if !still_valid {
                return;
            }
            if let Some(win) = app_for_main.get_window("main") {
                if win.is_visible().unwrap_or(false) {
                    return;
                }
            }
            if respect_dl && downloads::get_summary(&app_for_main).active_count > 0 {
                debug_log(&app_for_main, "Blocco rete saltato: download attivi");
                return;
            }
            set_network_blocked(&app_for_main, true);
        });
    });
}

fn schedule_deep_freeze_timer(app: &AppHandle, delay_secs: u32) {
    if delay_secs == 0 {
        enter_deep_freeze(app, false);
        return;
    }

    let my_gen = app
        .try_state::<AppLifecycleState>()
        .map(|s| s.freeze_gen.fetch_add(1, Ordering::SeqCst) + 1)
        .unwrap_or(0);
    if my_gen == 0 {
        return;
    }

    debug_log(app, &format!("Timer freeze profondo avviato: {delay_secs}s"));
    let app_handle = app.clone();
    std::thread::spawn(move || {
        for _ in 0..delay_secs {
            std::thread::sleep(Duration::from_secs(1));
            let still_valid = app_handle
                .try_state::<AppLifecycleState>()
                .map(|s| {
                    s.freeze_gen.load(Ordering::SeqCst) == my_gen
                        && !s.quitting.load(Ordering::SeqCst)
                })
                .unwrap_or(false);
            if !still_valid {
                return;
            }
        }

        let app_for_main = app_handle.clone();
        let _ = app_handle.run_on_main_thread(move || {
            let still_valid = app_for_main
                .try_state::<AppLifecycleState>()
                .map(|s| {
                    s.freeze_gen.load(Ordering::SeqCst) == my_gen
                        && !s.quitting.load(Ordering::SeqCst)
                })
                .unwrap_or(false);
            if still_valid {
                enter_deep_freeze(&app_for_main, false);
            }
        });
    });
}

pub fn force_deep_freeze_now(app: &AppHandle) {
    cancel_tray_timers(app);
    perf_monitor::stop();
    window_state::flush_window_state(app);
    if let Some(window) = app.get_window("main") {
        let _ = window.hide();
    }
    enter_deep_freeze(app, true);
}

pub fn show_and_focus_main(app: &AppHandle) {
    cancel_tray_timers(app);
    wake_from_deep_freeze_if_needed(app);
    if let Some(window) = app.get_window("main") {
        if window.is_minimized().unwrap_or(false) {
            let _ = window.unminimize();
        }
        let _ = window.show();
        #[cfg(windows)]
        {
            if let Ok(hwnd) = window.hwnd() {
                force_foreground_hwnd(hwnd);
            }
        }
        let _ = window.set_focus();
    }
}

#[cfg(windows)]
fn force_foreground_hwnd(hwnd: windows::Win32::Foundation::HWND) {
    use windows::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
    use windows::Win32::UI::WindowsAndMessaging::{
        BringWindowToTop, GetForegroundWindow, GetWindowThreadProcessId, IsIconic,
        SetForegroundWindow, ShowWindow, SW_RESTORE, SW_SHOW,
    };

    unsafe {
        if IsIconic(hwnd).as_bool() {
            let _ = ShowWindow(hwnd, SW_RESTORE);
        } else {
            let _ = ShowWindow(hwnd, SW_SHOW);
        }
        if SetForegroundWindow(hwnd).as_bool() {
            return;
        }
        let fg = GetForegroundWindow();
        let fg_tid = if fg.0.is_null() {
            0
        } else {
            GetWindowThreadProcessId(fg, None)
        };
        let cur_tid = GetCurrentThreadId();
        let attached = fg_tid != 0 && fg_tid != cur_tid && AttachThreadInput(cur_tid, fg_tid, true).as_bool();
        let _ = BringWindowToTop(hwnd);
        let _ = SetForegroundWindow(hwnd);
        if attached {
            let _ = AttachThreadInput(cur_tid, fg_tid, false);
        }
    }
}

pub fn hide_main_to_tray(app: &AppHandle) {
    perf_monitor::stop();

    let (was_modal_open, was_downloads_open, was_menu_open) = app
        .try_state::<SharedAppearance>()
        .and_then(|st| {
            st.lock().ok().map(|mut g| {
                let open = g.preview_open;
                let dl_open = g.downloads_open;
                let menu_open = !g.toolbar_menu_kind.is_empty();
                g.preview_open = false;
                g.downloads_open = false;
                g.toolbar_menu_kind.clear();
                (open, dl_open, menu_open)
            })
        })
        .unwrap_or((false, false, false));

    if was_menu_open {
        if let Some(menu_wv) = app.get_webview("toolbar_menu") {
            let _ = menu_wv.hide();
        }
        let _ = app.emit(
            "toolbar-menu-changed",
            serde_json::json!({ "kind": "", "anchor_x": 0 }),
        );
    }

    if was_downloads_open {
        if let Some(downloads_wv) = app.get_webview("downloads") {
            let _ = downloads_wv.hide();
        }
        let _ = app.emit("downloads-popover-changed", false);
    }

    if was_modal_open {
        if let Some(gemini_wv) = app.get_webview("gemini") {
            let _ = gemini_wv.eval("if (window.__geminiSetModalBlur) window.__geminiSetModalBlur(false);");
        }
        if let Some(settings_wv) = app.get_webview("settings") {
            let _ = settings_wv.hide();
        }
        let _ = app.emit("modal-state-changed", false);
    }

    window_state::flush_window_state(app);

    if let Some(window) = app.get_window("main") {
        let _ = window.hide();
    }

    let is_quitting = app
        .try_state::<AppLifecycleState>()
        .map(|s| s.quitting.load(Ordering::SeqCst))
        .unwrap_or(false);
    if is_quitting {
        cancel_tray_timers(app);
        return;
    }

    let (always_active, freeze_secs, net_enabled, net_block_secs, respect_dl, aggressive_trim) = app
        .try_state::<settings::SettingsState>()
        .and_then(|st| {
            st.0.lock().ok().map(|g| {
                let net_clamped = g.tray_network_block_seconds.min(g.deep_freeze_seconds);
                (
                    g.tray_always_active,
                    g.deep_freeze_seconds,
                    g.tray_network_enabled,
                    net_clamped,
                    g.respect_active_downloads,
                    g.aggressive_ram_trim,
                )
            })
        })
        .unwrap_or((false, 180, false, 60, true, true));

    if always_active {
        cancel_tray_timers(app);
        debug_log(app, "Chiusura nel tray: modalità sempre attiva (nessuna sospensione)");
        return;
    }

    let has_active_downloads = downloads::get_summary(app).active_count > 0;
    if respect_dl && has_active_downloads {
        cancel_tray_timers(app);
        debug_log(app, "Chiusura nel tray: download attivi, sospensione/freeze posticipati");
        return;
    }

    if freeze_secs == 0 {
        enter_deep_freeze(app, false);
        return;
    }

    suspend_gemini_webview(app, aggressive_trim);
    if !net_enabled {
        schedule_network_block_timer(app, net_block_secs, respect_dl);
    }
    schedule_deep_freeze_timer(app, freeze_secs);
}

pub fn open_settings_modal(app: &AppHandle) {
    show_and_focus_main(app);
    perf_monitor::stop();
    if let Some(state) = app.try_state::<SharedAppearance>() {
        if let Ok(mut guard) = state.lock() {
            let was_dl = guard.downloads_open;
            let was_menu = !guard.toolbar_menu_kind.is_empty();
            guard.downloads_open = false;
            guard.toolbar_menu_kind.clear();
            guard.preview_open = true;
            let snapshot = guard.clone();
            drop(guard);
            if was_dl {
                let _ = app.emit("downloads-popover-changed", false);
            }
            if was_menu {
                let _ = app.emit(
                    "toolbar-menu-changed",
                    serde_json::json!({ "kind": "", "anchor_x": 0 }),
                );
            }
            if let Some(gemini_wv) = app.get_webview("gemini") {
                let _ = gemini_wv.eval("if (window.__geminiSetModalBlur) window.__geminiSetModalBlur(true);");
            }
            theme::sync_layout(app, &snapshot, false);
            let _ = app.emit("modal-state-changed", true);
        }
    }
}

pub fn toggle_main_from_tray(app: &AppHandle) {
    if let Some(window) = app.get_window("main") {
        let visible = window.is_visible().unwrap_or(false);
        let minimized = window.is_minimized().unwrap_or(false);
        if visible && !minimized {
            hide_main_to_tray(app);
        } else {
            show_and_focus_main(app);
        }
    }
}

pub fn toggle_main_from_hotkey(app: &AppHandle) {
    if let Some(window) = app.get_window("main") {
        let visible = window.is_visible().unwrap_or(false);
        let minimized = window.is_minimized().unwrap_or(false);
        let focused = window.is_focused().unwrap_or(false);
        if visible && !minimized && focused {
            hide_main_to_tray(app);
        } else {
            show_and_focus_main(app);
        }
    }
}

#[cfg(windows)]
pub struct SingleInstanceGuard {
    mutex_raw: isize,
    event_raw: isize,
}

#[cfg(not(windows))]
pub struct SingleInstanceGuard;

impl SingleInstanceGuard {
    #[cfg(windows)]
    pub fn event_raw(&self) -> isize {
        self.event_raw
    }

    #[cfg(not(windows))]
    pub fn event_raw(&self) -> isize {
        0
    }
}

#[cfg(windows)]
impl Drop for SingleInstanceGuard {
    fn drop(&mut self) {
        use std::ffi::c_void;
        use windows::Win32::Foundation::{CloseHandle, HANDLE};
        unsafe {
            if self.event_raw != 0 {
                let _ = CloseHandle(HANDLE(self.event_raw as *mut c_void));
            }
            if self.mutex_raw != 0 {
                let _ = CloseHandle(HANDLE(self.mutex_raw as *mut c_void));
            }
        }
    }
}

#[cfg(windows)]
pub fn try_acquire_single_instance() -> Option<SingleInstanceGuard> {
    use windows::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS};
    use windows::Win32::System::Threading::{
        CreateEventW, CreateMutexW, OpenEventW, SetEvent, EVENT_MODIFY_STATE,
    };
    use windows_core::w;

    unsafe {
        let mutex = CreateMutexW(None, false, w!("Local\\GeminiDesktop_SingleInstance_Mutex_v1"))
            .ok()?;
        if GetLastError() == ERROR_ALREADY_EXISTS {
            if let Ok(evt) = OpenEventW(
                EVENT_MODIFY_STATE,
                false,
                w!("Local\\GeminiDesktop_WakeEvent_v1"),
            ) {
                let _ = SetEvent(evt);
                let _ = CloseHandle(evt);
            }
            let _ = CloseHandle(mutex);
            return None;
        }

        let event = CreateEventW(None, false, false, w!("Local\\GeminiDesktop_WakeEvent_v1"))
            .ok();
        let event_raw = event.map(|h| h.0 as isize).unwrap_or(0);
        Some(SingleInstanceGuard {
            mutex_raw: mutex.0 as isize,
            event_raw,
        })
    }
}

#[cfg(not(windows))]
pub fn try_acquire_single_instance() -> Option<SingleInstanceGuard> {
    Some(SingleInstanceGuard)
}

#[cfg(windows)]
pub fn spawn_wake_listener(event_raw: isize, app: AppHandle) {
    if event_raw == 0 {
        return;
    }
    std::thread::spawn(move || {
        use std::ffi::c_void;
        use windows::Win32::Foundation::{HANDLE, WAIT_OBJECT_0};
        use windows::Win32::System::Threading::{WaitForSingleObject, INFINITE};

        let handle = HANDLE(event_raw as *mut c_void);
        loop {
            let res = unsafe { WaitForSingleObject(handle, INFINITE) };
            if res == WAIT_OBJECT_0 {
                let app_clone = app.clone();
                let _ = app.run_on_main_thread(move || {
                    show_and_focus_main(&app_clone);
                });
            } else {
                break;
            }
        }
    });
}

#[cfg(not(windows))]
pub fn spawn_wake_listener(_event_raw: isize, _app: AppHandle) {}

#[cfg(windows)]
pub fn set_autostart(enabled: bool) -> Result<(), String> {
    use windows::Win32::Foundation::ERROR_FILE_NOT_FOUND;
    use windows::Win32::System::Registry::{
        RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegSetValueExW, HKEY, HKEY_CURRENT_USER,
        KEY_SET_VALUE, REG_SZ,
    };
    use windows_core::w;

    unsafe {
        let mut hkey = HKEY::default();
        let open_res = RegOpenKeyExW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run"),
            Some(0),
            KEY_SET_VALUE,
            &mut hkey,
        );
        if open_res.is_err() {
            return Err(format!("RegOpenKeyExW fallito: {open_res:?}"));
        }

        let value_name = w!("Gemini Desktop");
        let result = if enabled {
            let exe_path = std::env::current_exe().map_err(|e| e.to_string())?;
            let quoted = format!("\"{}\"", exe_path.to_string_lossy());
            let wide: Vec<u16> = quoted.encode_utf16().chain(std::iter::once(0)).collect();
            let byte_slice: &[u8] =
                std::slice::from_raw_parts(wide.as_ptr() as *const u8, wide.len() * 2);
            let set_res = RegSetValueExW(hkey, value_name, Some(0), REG_SZ, Some(byte_slice));
            if set_res.is_err() {
                Err(format!("RegSetValueExW fallito: {set_res:?}"))
            } else {
                Ok(())
            }
        } else {
            let del_res = RegDeleteValueW(hkey, value_name);
            if del_res.is_err() && del_res != ERROR_FILE_NOT_FOUND {
                Err(format!("RegDeleteValueW fallito: {del_res:?}"))
            } else {
                Ok(())
            }
        };

        let _ = RegCloseKey(hkey);
        result
    }
}

#[cfg(not(windows))]
pub fn set_autostart(_enabled: bool) -> Result<(), String> {
    Ok(())
}

#[cfg(windows)]
pub fn is_foreground_fullscreen(own_hwnd: Option<isize>) -> bool {
    use windows::Win32::Foundation::RECT;
    use windows::Win32::Graphics::Gdi::{
        GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST,
    };
    use windows::Win32::UI::Shell::{
        SHQueryUserNotificationState, QUNS_PRESENTATION_MODE, QUNS_RUNNING_D3D_FULL_SCREEN,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        GetClassNameW, GetDesktopWindow, GetForegroundWindow, GetShellWindow, GetWindowRect,
    };

    unsafe {
        if let Ok(state) = SHQueryUserNotificationState() {
            // Avoid QUNS_BUSY: on Windows 11 it frequently returns true even on normal desktop states.
            if state == QUNS_RUNNING_D3D_FULL_SCREEN || state == QUNS_PRESENTATION_MODE {
                return true;
            }
        }

        let fg = GetForegroundWindow();
        if fg.0.is_null() {
            return false;
        }
        if let Some(own) = own_hwnd {
            if fg.0 as isize == own {
                return false;
            }
        }
        if fg == GetDesktopWindow() || fg == GetShellWindow() {
            return false;
        }

        // Ignore Windows shell / desktop / tray / Start overlay classes whose rect spans the monitor.
        let mut class_buf = [0u16; 128];
        let class_len = GetClassNameW(fg, &mut class_buf);
        if class_len > 0 {
            let class_name = String::from_utf16_lossy(&class_buf[..class_len as usize]);
            if matches!(
                class_name.as_str(),
                "Progman"
                    | "WorkerW"
                    | "Shell_TrayWnd"
                    | "Shell_SecondaryTrayWnd"
                    | "Windows.UI.Core.CoreWindow"
                    | "NotifyIconOverflowWindow"
                    | "TopLevelWindowForOverflowXamlIsland"
            ) {
                return false;
            }
        }

        let mut win_rect = RECT::default();
        if GetWindowRect(fg, &mut win_rect).is_err() {
            return false;
        }

        let monitor = MonitorFromWindow(fg, MONITOR_DEFAULTTONEAREST);
        if monitor.0.is_null() {
            return false;
        }
        let mut mi = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if !GetMonitorInfoW(monitor, &mut mi).as_bool() {
            return false;
        }

        let rc = mi.rcMonitor;
        win_rect.left <= rc.left
            && win_rect.top <= rc.top
            && win_rect.right >= rc.right
            && win_rect.bottom >= rc.bottom
    }
}

#[cfg(not(windows))]
pub fn is_foreground_fullscreen(_own_hwnd: Option<isize>) -> bool {
    false
}
