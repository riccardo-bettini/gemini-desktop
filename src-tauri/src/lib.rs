mod app_icons;
mod audio;
mod commands;
mod downloads;
mod hotkeys;
mod icons;
mod notifications;
mod perf_monitor;
mod platform;
mod settings;
mod theme;
mod tray;
mod window_state;

use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Mutex,
};
use tauri::{
    webview::PageLoadEvent, window::Color, Emitter, LogicalPosition, LogicalSize, Manager, Theme,
    WebviewBuilder, WebviewUrl, WindowBuilder, WindowEvent,
};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let Some(instance_guard) = platform::try_acquire_single_instance() else {
        return;
    };
    let wake_event_raw = instance_guard.event_raw();

    let loaded_settings = settings::AppSettings::load();
    let autostart_enabled = loaded_settings.autostart;
    let auto_check_updates = loaded_settings.auto_check_updates;
    let update_check_delay_secs = loaded_settings.update_check_delay_secs;
    let debug_logging_enabled = loaded_settings.debug_logging;
    let initial_shortcut = loaded_settings.global_shortcut.clone();
    let initial_icon = icons::normalize_icon_id(&loaded_settings.app_icon).to_string();
    let saved_win_state = window_state::SavedWindowState::load();

    let initial_appearance = theme::AppearanceState {
        fancy_style: loaded_settings.fancy_style,
        backdrop_mode: loaded_settings.backdrop_mode.clone(),
        flat_hex_color: loaded_settings.flat_hex_color.clone(),
        flat_opacity: loaded_settings.flat_opacity.clamp(0.0, 1.0),
        theme_mode: loaded_settings.theme_mode.clone(),
        gradient_opacity: loaded_settings.gradient.contrast,
        gradient_is_dark: loaded_settings.gradient.tone != "light",
        preview_open: false,
        downloads_open: false,
        toolbar_menu_kind: String::new(),
        toolbar_menu_anchor_x: 0,
        toolbar_menu_height: 220,
        notifications_visible: false,
        notifications_height: 0,
        notification_rects: Vec::new(),
    };

    let loaded_downloads = downloads::load_history();

    tauri::Builder::default()
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(settings::SettingsState(Mutex::new(loaded_settings)))
        .manage(Mutex::new(initial_appearance))
        .manage(commands::IconPreviewState(Mutex::new(initial_icon.clone())))
        .manage(commands::AudioDevicesState(Mutex::new(Default::default())))
        .manage(commands::ViewModeState::default())
        .manage(downloads::DownloadsState(Mutex::new(loaded_downloads)))
        .manage(notifications::NotificationsState::default())
        .manage(notifications::PendingScreenPermissions::default())
        .manage(window_state::WindowStateStore(Mutex::new(
            saved_win_state.clone().unwrap_or_default(),
        )))
        .manage(platform::AppLifecycleState::default())
        .invoke_handler(tauri::generate_handler![
            commands::get_appearance,
            commands::set_appearance,
            commands::set_preview_open,
            commands::get_system_theme,
            commands::win_minimize,
            commands::win_toggle_maximize,
            commands::win_is_maximized,
            commands::win_close,
            commands::win_hide_to_tray,
            commands::win_toggle_always_on_top,
            commands::win_is_always_on_top,
            commands::win_start_drag,
            commands::get_view_mode,
            commands::set_view_mode,
            commands::launch_antigravity,
            commands::pick_external_app,
            commands::launch_external_app,
            commands::toggle_toolbar_menu,
            commands::set_toolbar_menu_height,
            commands::get_perf_snapshot,
            commands::get_settings,
            commands::save_settings,
            commands::preview_settings,
            commands::request_close_settings,
            commands::sync_gemini_theme,
            commands::report_audio_devices,
            commands::get_audio_devices,
            commands::get_downloads,
            commands::toggle_downloads_popover,
            commands::cancel_download,
            commands::open_download_file,
            commands::show_download_in_folder,
            commands::remove_download_item,
            commands::clear_download_history,
            commands::get_default_download_dir,
            commands::pick_download_folder,
            commands::get_notifications,
            commands::dismiss_notification,
            commands::set_notifications_layout,
            commands::resolve_permission_prompt,
            commands::request_screen_permission,
            commands::trigger_test_notification,
            commands::get_lifecycle_status,
            commands::force_deep_freeze_now,
            commands::check_for_updates,
            commands::install_update,
        ])
        .setup(move |app| {
            let webview_dir = app.path().app_local_data_dir()?.join("WebView2");
            std::fs::create_dir_all(&webview_dir)?;

            let initial_state = app
                .state::<commands::SharedAppearance>()
                .lock()
                .map(|g| g.clone())
                .unwrap_or_default();

            let (init_w, init_h) = if let Some(ref st) = saved_win_state {
                (st.width as f64, st.height as f64)
            } else {
                (1280.0, 820.0)
            };

            // Create hidden with WS_EX_NOREDIRECTIONBITMAP so Windows never allocates a white GDI redirection bitmap
            let mut win_builder = WindowBuilder::new(app, "main")
                .title("Gemini Desktop")
                .inner_size(init_w, init_h)
                .min_inner_size(commands::PHONE_VIEW_WIDTH_LOGICAL, commands::PHONE_VIEW_HEIGHT_LOGICAL)
                .visible(false)
                .decorations(false)
                .transparent(true)
                .shadow(true)
                .resizable(true);

            if let Some(ref st) = saved_win_state {
                win_builder = win_builder.position(st.x as f64, st.y as f64);
            } else {
                win_builder = win_builder.center();
            }

            #[cfg(windows)]
            {
                win_builder = win_builder.no_redirection_bitmap(true);
            }

            let window = win_builder.build()?;
            theme::install_no_sysmenu_subclass(&window);

            // Child WebView 1: Local custom shell (top bar, Zen frame, Antigravity controls)
            let shell_builder = WebviewBuilder::new("shell", WebviewUrl::App("index.html".into()))
                .transparent(true)
                .background_color(Color(0, 0, 0, 0))
                .data_directory(webview_dir.clone());

            let shell = window.add_child(
                shell_builder,
                LogicalPosition::new(0.0, 0.0),
                LogicalSize::new(init_w, init_h),
            )?;

            // Child WebView 2: Gemini web app positioned inside the frame
            let top_h = 36.0;
            let _gemini = attach_gemini_webview(
                app.handle(),
                &window,
                &webview_dir,
                initial_state.fancy_style,
                init_w,
                init_h,
            )?;

            // Child WebViews 3-5: Secondary overlays/popovers (recreated automatically after deep freeze)
            attach_secondary_webviews(app.handle(), &window, &webview_dir, init_w, init_h, top_h)?;

            #[cfg(windows)]
            {
                use webview2_com::Microsoft::Web::WebView2::Win32::{
                    ICoreWebView2Controller2, COREWEBVIEW2_COLOR,
                };
                use windows_core::Interface;

                let transparent_bg = COREWEBVIEW2_COLOR {
                    A: 0,
                    R: 0,
                    G: 0,
                    B: 0,
                };

                let _ = shell.with_webview(move |wv| unsafe {
                    if let Ok(c2) = wv.controller().cast::<ICoreWebView2Controller2>() {
                        let _ = c2.SetDefaultBackgroundColor(transparent_bg);
                    }
                });
            }

            // Sync layout, reveal window, then apply DWM backdrop on live visible HWND
            theme::sync_layout(app.handle(), &initial_state, true);
            window.show()?;
            if saved_win_state.as_ref().is_some_and(|s| s.maximized) {
                let _ = window.maximize();
            }
            theme::apply_backdrop(&window, &initial_state);

            // Single-instance wake listener, autostart sync, global hotkey, and system tray
            platform::spawn_wake_listener(wake_event_raw, app.handle().clone());
            if autostart_enabled {
                let _ = platform::set_autostart(true);
            }
            let hotkey_manager = hotkeys::HotkeyManager::start(app.handle().clone(), initial_shortcut);
            app.manage(hotkey_manager);
            tray::setup_tray(app, &initial_icon)?;
            icons::apply_runtime_icon(app.handle(), &initial_icon);
            let _ = icons::materialize_ico(&initial_icon);

            // Optional delayed auto-check for updates on startup
            if auto_check_updates {
                let update_app = app.handle().clone();
                let delay = std::time::Duration::from_secs(update_check_delay_secs as u64);
                std::thread::spawn(move || {
                    if !delay.is_zero() {
                        std::thread::sleep(delay);
                    }
                    tauri::async_runtime::spawn(async move {
                        if let Err(err) = commands::check_for_updates(update_app).await {
                            if debug_logging_enabled {
                                eprintln!("[Gemini Desktop] auto update check failed: {}", err);
                            }
                        }
                    });
                });
            }

            // Fast resize & theme sync (zero eval() during resize)
            let event_app = app.handle().clone();
            let event_window = window.clone();
            let last_maximized = Arc::new(AtomicBool::new(
                saved_win_state.as_ref().is_some_and(|s| s.maximized),
            ));
            window.on_window_event(move |event| match event {
                WindowEvent::Moved(_) => {
                    if let Some(store) = event_app.try_state::<window_state::WindowStateStore>() {
                        window_state::capture_window_state(&event_window, &store);
                    }
                }
                WindowEvent::Resized(size) => {
                    let snapshot = event_app
                        .state::<commands::SharedAppearance>()
                        .lock()
                        .map(|g| g.clone())
                        .unwrap_or_default();
                    theme::sync_bounds_physical(&event_app, &snapshot, size.width, size.height);
                    let is_max = event_window.is_maximized().unwrap_or(false);
                    if last_maximized.swap(is_max, Ordering::Relaxed) != is_max {
                        let _ = event_app.emit("window-maximized", is_max);
                    }
                    let scale = event_window.scale_factor().unwrap_or(1.0);
                    let logical_w = (size.width as f64) / scale;
                    let computed_mode = commands::compute_view_mode_for_width(
                        logical_w,
                        is_max,
                        snapshot.fancy_style,
                    );
                    if let Some(vs) = event_app.try_state::<commands::ViewModeState>() {
                        if let Ok(mut guard) = vs.0.lock() {
                            if computed_mode == "pc" && guard.is_phone_mode {
                                guard.is_phone_mode = false;
                            }
                            if guard.last_emitted_mode != computed_mode {
                                guard.last_emitted_mode = computed_mode.to_string();
                                drop(guard);
                                let _ = event_app.emit("view-mode-changed", computed_mode);
                            }
                        }
                    }
                    if let Some(store) = event_app.try_state::<window_state::WindowStateStore>() {
                        window_state::capture_window_state(&event_window, &store);
                    }
                }
                WindowEvent::ScaleFactorChanged { .. } => {
                    let snapshot = event_app
                        .state::<commands::SharedAppearance>()
                        .lock()
                        .map(|g| g.clone())
                        .unwrap_or_default();
                    theme::sync_layout(&event_app, &snapshot, false);
                }
                WindowEvent::ThemeChanged(new_theme) => {
                    let snapshot = event_app
                        .state::<commands::SharedAppearance>()
                        .lock()
                        .map(|g| g.clone())
                        .unwrap_or_default();
                    theme::apply_backdrop(&event_window, &snapshot);
                    let label = match new_theme {
                        Theme::Light => "light",
                        _ => "dark",
                    };
                    let _ = event_app.emit("system-theme-changed", label);
                }
                WindowEvent::CloseRequested { api, .. } => {
                    let quitting = event_app
                        .try_state::<platform::AppLifecycleState>()
                        .is_some_and(|l| l.quitting.load(Ordering::Relaxed));
                    let hide_on_close = event_app
                        .try_state::<settings::SettingsState>()
                        .and_then(|st| st.0.lock().ok().map(|s| s.hide_on_close))
                        .unwrap_or(true);
                    if !quitting && hide_on_close {
                        api.prevent_close();
                        platform::hide_main_to_tray(&event_app);
                    } else {
                        window_state::flush_window_state(&event_app);
                    }
                }
                _ => {}
            });

            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running Gemini Desktop");

    drop(instance_guard);
}

fn is_internal_google_url(url: &url::Url) -> bool {
    match url.scheme() {
        "about" | "blob" | "data" => true,
        "http" | "https" => {
            let Some(host) = url.host_str() else {
                return false;
            };
            let h = host.to_ascii_lowercase();
            if url.path() == "/url"
                && (h.starts_with("www.google.") || h == "google.com" || h.ends_with(".google.com"))
            {
                return false;
            }
            h == "gemini.google.com"
                || h == "google.com"
                || h.ends_with(".google.com")
                || h.starts_with("accounts.google.")
                || h.starts_with("www.google.")
                || h.starts_with("consent.google.")
                || h == "accounts.youtube.com"
                || h.ends_with(".gstatic.com")
                || h.ends_with(".googleapis.com")
                || h.ends_with(".googleusercontent.com")
        }
        _ => false,
    }
}

fn is_internal_popup_url(url: &url::Url) -> bool {
    match url.scheme() {
        "about" | "blob" | "data" => true,
        "http" | "https" => {
            let Some(host) = url.host_str() else {
                return false;
            };
            let h = host.to_ascii_lowercase();
            h.starts_with("accounts.google.")
                || h == "accounts.youtube.com"
                || h == "myaccount.google.com"
                || h.starts_with("consent.google.")
        }
        _ => false,
    }
}

fn open_external_url(url: &str) {
    if !url.starts_with("http://") && !url.starts_with("https://") {
        return;
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let _ = std::process::Command::new("rundll32")
            .args(["url.dll,FileProtocolHandler", url])
            .creation_flags(0x08000000)
            .spawn();
    }
}

fn unique_file_path(dir: &std::path::Path, file_name: &str) -> std::path::PathBuf {
    let candidate = dir.join(file_name);
    if !candidate.exists() {
        return candidate;
    }
    let path = std::path::Path::new(file_name);
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("download");
    let ext = path.extension().and_then(|e| e.to_str());
    for i in 1..10_000 {
        let numbered = match ext {
            Some(e) if !e.is_empty() => format!("{stem} ({i}).{e}"),
            _ => format!("{stem} ({i})"),
        };
        let next = dir.join(numbered);
        if !next.exists() {
            return next;
        }
    }
    candidate
}

#[cfg(windows)]
fn prompt_save_file_dialog(file_name: &str, default_dir: &str) -> Option<std::path::PathBuf> {
    use std::mem::size_of;
    use windows::Win32::UI::Controls::Dialogs::{
        GetSaveFileNameW, OFN_OVERWRITEPROMPT, OFN_PATHMUSTEXIST, OPENFILENAMEW,
    };
    use windows_core::{PCWSTR, PWSTR};

    let mut file_buf = vec![0u16; 1024];
    for (i, ch) in file_name.encode_utf16().take(file_buf.len() - 1).enumerate() {
        file_buf[i] = ch;
    }

    let _ = std::fs::create_dir_all(default_dir);
    let initial_dir: Vec<u16> = default_dir
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    let filter: Vec<u16> = "Tutti i file (*.*)\0*.*\0\0".encode_utf16().collect();

    let mut ofn = OPENFILENAMEW {
        lStructSize: size_of::<OPENFILENAMEW>() as u32,
        lpstrFilter: PCWSTR::from_raw(filter.as_ptr()),
        lpstrFile: PWSTR::from_raw(file_buf.as_mut_ptr()),
        nMaxFile: file_buf.len() as u32,
        lpstrInitialDir: PCWSTR::from_raw(initial_dir.as_ptr()),
        Flags: OFN_OVERWRITEPROMPT | OFN_PATHMUSTEXIST,
        ..Default::default()
    };

    let ok = unsafe { GetSaveFileNameW(&mut ofn).as_bool() };
    if !ok {
        return None;
    }
    let len = file_buf.iter().position(|&c| c == 0).unwrap_or(file_buf.len());
    let chosen = String::from_utf16_lossy(&file_buf[..len]);
    if chosen.is_empty() {
        None
    } else {
        Some(std::path::PathBuf::from(chosen))
    }
}

#[cfg(windows)]
fn apply_profile_permissions_core(
    core: &webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2,
    settings: &settings::AppSettings,
) {
    use webview2_com::Microsoft::Web::WebView2::Win32::{
        ICoreWebView2Profile4, ICoreWebView2_13, COREWEBVIEW2_PERMISSION_KIND_CAMERA,
        COREWEBVIEW2_PERMISSION_KIND_CLIPBOARD_READ, COREWEBVIEW2_PERMISSION_KIND_MICROPHONE,
        COREWEBVIEW2_PERMISSION_KIND_NOTIFICATIONS, COREWEBVIEW2_PERMISSION_STATE_ALLOW,
        COREWEBVIEW2_PERMISSION_STATE_DEFAULT, COREWEBVIEW2_PERMISSION_STATE_DENY,
    };
    use windows_core::{Interface, PCWSTR};

    let Ok(core13) = core.cast::<ICoreWebView2_13>() else {
        return;
    };
    let Ok(profile) = (unsafe { core13.Profile() }) else {
        return;
    };
    let Ok(profile4) = profile.cast::<ICoreWebView2Profile4>() else {
        return;
    };

    let origin: Vec<u16> = "https://gemini.google.com"
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();

    let to_state = |mode: &str| match mode {
        "allow" => COREWEBVIEW2_PERMISSION_STATE_ALLOW,
        "deny" => COREWEBVIEW2_PERMISSION_STATE_DENY,
        _ => COREWEBVIEW2_PERMISSION_STATE_DEFAULT,
    };

    let entries = [
        (COREWEBVIEW2_PERMISSION_KIND_MICROPHONE, settings.perm_microphone.as_str()),
        (COREWEBVIEW2_PERMISSION_KIND_CAMERA, settings.perm_camera.as_str()),
        (COREWEBVIEW2_PERMISSION_KIND_CLIPBOARD_READ, settings.perm_clipboard.as_str()),
        (COREWEBVIEW2_PERMISSION_KIND_NOTIFICATIONS, settings.perm_notifications.as_str()),
    ];

    unsafe {
        for (kind, mode) in entries {
            let _ = profile4.SetPermissionState(
                kind,
                PCWSTR::from_raw(origin.as_ptr()),
                to_state(mode),
                None,
            );
        }
    }
}

pub fn attach_gemini_webview(
    app: &tauri::AppHandle,
    window: &tauri::Window,
    webview_dir: &std::path::Path,
    fancy_style: bool,
    init_w: f64,
    init_h: f64,
) -> tauri::Result<tauri::Webview> {
    let url = url::Url::parse("https://gemini.google.com/app").expect("valid Gemini URL");
    let page_load_app = app.clone();
    let gemini_builder = WebviewBuilder::new("gemini", WebviewUrl::External(url))
        .transparent(true)
        .background_color(Color(0, 0, 0, 0))
        .disable_drag_drop_handler()
        .data_directory(webview_dir.to_path_buf())
        .initialization_script(include_str!("inject.js"))
        .on_navigation(|url| {
            if is_internal_google_url(url) {
                true
            } else {
                eprintln!("[Gemini Desktop] opening external url: {}", url);
                open_external_url(url.as_str());
                false
            }
        })
        .on_new_window(|url, _features| {
            if is_internal_popup_url(&url) {
                tauri::webview::NewWindowResponse::Allow
            } else {
                eprintln!("[Gemini Desktop] opening external url (new window): {}", url);
                open_external_url(url.as_str());
                tauri::webview::NewWindowResponse::Deny
            }
        })
        .on_page_load(move |webview, payload| {
            if matches!(payload.event(), PageLoadEvent::Finished) {
                let fancy = page_load_app
                    .state::<commands::SharedAppearance>()
                    .lock()
                    .map(|g| g.fancy_style)
                    .unwrap_or(true);
                let _ = webview.eval(format!(
                    "window.__geminiSetFancy && window.__geminiSetFancy({});",
                    fancy
                ));
                let audio_cfg = page_load_app
                    .state::<settings::SettingsState>()
                    .0
                    .lock()
                    .map(|s| {
                        serde_json::json!({
                            "audioInputId": s.audio_input_id,
                            "audioInputLabel": s.audio_input_label,
                            "audioOutputId": s.audio_output_id,
                            "audioOutputLabel": s.audio_output_label,
                            "permScreen": s.perm_screen,
                        })
                    })
                    .unwrap_or_else(|_| {
                        serde_json::json!({
                            "audioInputId": "",
                            "audioInputLabel": "",
                            "audioOutputId": "",
                            "audioOutputLabel": "",
                            "permScreen": "ask",
                        })
                    });
                let _ = webview.eval(format!(
                    "if (window.__geminiApplyAudioSettings) window.__geminiApplyAudioSettings({}); if (window.__geminiRefreshAudioDevices) window.__geminiRefreshAudioDevices();",
                    audio_cfg
                ));
            }
        });

    let top_h = 36.0;
    let pad = if fancy_style { 8.0 } else { 0.0 };
    let gemini = window.add_child(
        gemini_builder,
        LogicalPosition::new(pad, top_h),
        LogicalSize::new((init_w - pad * 2.0).max(100.0), (init_h - top_h - pad).max(100.0)),
    )?;

    #[cfg(windows)]
    {
        use webview2_com::Microsoft::Web::WebView2::Win32::{
            ICoreWebView2Controller2, ICoreWebView2PermissionRequestedEventArgs3,
            ICoreWebView2Settings4, ICoreWebView2_2, ICoreWebView2_4, COREWEBVIEW2_COLOR,
            COREWEBVIEW2_DOWNLOAD_STATE_COMPLETED, COREWEBVIEW2_DOWNLOAD_STATE_INTERRUPTED,
            COREWEBVIEW2_PERMISSION_KIND_CAMERA, COREWEBVIEW2_PERMISSION_KIND_CLIPBOARD_READ,
            COREWEBVIEW2_PERMISSION_KIND_MICROPHONE,
            COREWEBVIEW2_PERMISSION_KIND_MULTIPLE_AUTOMATIC_DOWNLOADS,
            COREWEBVIEW2_PERMISSION_KIND_NOTIFICATIONS, COREWEBVIEW2_PERMISSION_STATE_ALLOW,
            COREWEBVIEW2_PERMISSION_STATE_DEFAULT, COREWEBVIEW2_PERMISSION_STATE_DENY,
            COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL,
        };
        use webview2_com::{
            take_pwstr, BytesReceivedChangedEventHandler, DownloadStartingEventHandler,
            PermissionRequestedEventHandler, StateChangedEventHandler,
            WebResourceRequestedEventHandler,
        };
        use windows_core::{w, Interface, PCWSTR, PWSTR};

        let transparent_bg = COREWEBVIEW2_COLOR {
            A: 0,
            R: 0,
            G: 0,
            B: 0,
        };

        let perm_app = app.clone();
        let dl_app = app.clone();
        if let Err(err) = gemini.with_webview(move |wv| unsafe {
            let controller = wv.controller();
            if let Ok(c2) = controller.cast::<ICoreWebView2Controller2>() {
                let _ = c2.SetDefaultBackgroundColor(transparent_bg);
            }
            if let Ok(core) = controller.CoreWebView2() {
                if let Ok(settings) = core.Settings() {
                    if let Ok(s4) = settings.cast::<ICoreWebView2Settings4>() {
                        if let Err(e) = s4.SetIsPasswordAutosaveEnabled(false) {
                            eprintln!("[Gemini Desktop] Failed to disable password autosave: {e:?}");
                        }
                    }
                }

                // Reset any stale persisted permissions in WebView2 profile so app settings are the single source of truth
                let init_perms = perm_app
                    .state::<settings::SettingsState>()
                    .0
                    .lock()
                    .map(|g| g.clone())
                    .unwrap_or_default();
                if let Ok(settings) = core.Settings() {
                    let _ = settings.SetAreDevToolsEnabled(init_perms.devtools_enabled);
                }
                apply_profile_permissions_core(&core, &init_perms);

                // Tray network blocker: intercepts outgoing requests only while AppLifecycleState.network_blocked is true
                let net_app = perm_app.clone();
                if core
                    .AddWebResourceRequestedFilter(w!("*"), COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL)
                    .is_ok()
                {
                    let mut wrr_token: i64 = 0;
                    let wrr_handler = WebResourceRequestedEventHandler::create(Box::new(
                        move |sender, args| {
                            let (Some(sender), Some(args)) = (sender, args) else {
                                return Ok(());
                            };
                            let blocked = net_app
                                .try_state::<platform::AppLifecycleState>()
                                .map(|s| s.network_blocked.load(Ordering::SeqCst))
                                .unwrap_or(false);
                            if !blocked {
                                return Ok(());
                            }
                            if let Ok(wv2) = sender.cast::<ICoreWebView2_2>() {
                                if let Ok(env) = wv2.Environment() {
                                    if let Ok(resp) = env.CreateWebResourceResponse(
                                        None,
                                        403,
                                        w!("Blocked"),
                                        w!("Content-Type: text/plain"),
                                    ) {
                                        let _ = args.SetResponse(&resp);
                                    }
                                }
                            }
                            Ok(())
                        },
                    ));
                    let _ = core.add_WebResourceRequested(&wrr_handler, &mut wrr_token);
                }

                // PermissionRequested handler
                let mut perm_token: i64 = 0;
                let perm_handler = PermissionRequestedEventHandler::create(Box::new(
                    move |_sender, args| {
                        let Some(args) = args else {
                            return Ok(());
                        };
                        let mut kind = Default::default();
                        if args.PermissionKind(&mut kind).is_err() {
                            return Ok(());
                        }
                        let s = perm_app
                            .state::<settings::SettingsState>()
                            .0
                            .lock()
                            .map(|g| g.clone())
                            .unwrap_or_default();

                        let decision: Option<(&str, String)> =
                            if kind == COREWEBVIEW2_PERMISSION_KIND_MICROPHONE {
                                Some(("microphone", s.perm_microphone))
                            } else if kind == COREWEBVIEW2_PERMISSION_KIND_CAMERA {
                                Some(("camera", s.perm_camera))
                            } else if kind == COREWEBVIEW2_PERMISSION_KIND_CLIPBOARD_READ {
                                Some(("clipboard", s.perm_clipboard))
                            } else if kind == COREWEBVIEW2_PERMISSION_KIND_NOTIFICATIONS {
                                Some(("notifications", s.perm_notifications))
                            } else if kind == COREWEBVIEW2_PERMISSION_KIND_MULTIPLE_AUTOMATIC_DOWNLOADS {
                                Some(("multi_dl", "allow".to_string()))
                            } else {
                                None
                            };

                        if let Some((perm_key, mode)) = decision {
                            if let Ok(args3) =
                                args.cast::<ICoreWebView2PermissionRequestedEventArgs3>()
                            {
                                let _ = args3.SetSavesInProfile(false);
                            }
                            match mode.as_str() {
                                "allow" => {
                                    let _ = args.SetState(COREWEBVIEW2_PERMISSION_STATE_ALLOW);
                                }
                                "deny" => {
                                    let _ = args.SetState(COREWEBVIEW2_PERMISSION_STATE_DENY);
                                }
                                _ => {
                                    if let Ok(deferral) = args.GetDeferral() {
                                        let req_id = format!(
                                            "wv-{}",
                                            std::time::SystemTime::now()
                                                .duration_since(std::time::UNIX_EPOCH)
                                                .map(|d| d.as_nanos())
                                                .unwrap_or(0)
                                        );
                                        notifications::register_webview_permission(
                                            req_id.clone(),
                                            args.clone(),
                                            deferral,
                                            perm_key.to_string(),
                                        );
                                        notifications::show_permission_prompt(
                                            &perm_app,
                                            &req_id,
                                            perm_key,
                                        );
                                    } else {
                                        let _ = args.SetState(COREWEBVIEW2_PERMISSION_STATE_DENY);
                                    }
                                }
                            }
                        } else {
                            let _ = args.SetState(COREWEBVIEW2_PERMISSION_STATE_DEFAULT);
                        }
                        Ok(())
                    },
                ));
                let _ = core.add_PermissionRequested(&perm_handler, &mut perm_token);

                // DownloadStarting handler
                if let Ok(core4) = core.cast::<ICoreWebView2_4>() {
                    let mut dl_token: i64 = 0;
                    let dl_handler = DownloadStartingEventHandler::create(Box::new(
                        move |_sender, args| {
                            let Some(args) = args else {
                                return Ok(());
                            };
                            let mut pwstr = PWSTR::null();
                            let suggested_path = if args.ResultFilePath(&mut pwstr).is_ok() {
                                take_pwstr(pwstr)
                            } else {
                                String::new()
                            };
                            let file_name = std::path::Path::new(&suggested_path)
                                .file_name()
                                .and_then(|n| n.to_str())
                                .filter(|n| !n.is_empty())
                                .unwrap_or("download")
                                .to_string();

                            let (dl_mode, dl_path) = dl_app
                                .state::<settings::SettingsState>()
                                .0
                                .lock()
                                .map(|s| (s.download_mode.clone(), s.download_path.clone()))
                                .unwrap_or_else(|_| {
                                    ("default".to_string(), settings::default_download_dir())
                                });

                            let target_dir = if dl_mode == "default" || dl_path.trim().is_empty() {
                                settings::default_download_dir()
                            } else {
                                dl_path
                            };

                            let final_dest = if dl_mode == "ask" {
                                if let Some(chosen) =
                                    prompt_save_file_dialog(&file_name, &target_dir)
                                {
                                    let mut wide: Vec<u16> = chosen
                                        .to_string_lossy()
                                        .encode_utf16()
                                        .chain(std::iter::once(0))
                                        .collect();
                                    let _ =
                                        args.SetResultFilePath(PCWSTR::from_raw(wide.as_mut_ptr()));
                                    let _ = args.SetHandled(true);
                                    Some(chosen)
                                } else {
                                    let _ = args.SetCancel(true);
                                    let _ = args.SetHandled(true);
                                    None
                                }
                            } else {
                                let dir_path = std::path::PathBuf::from(&target_dir);
                                let _ = std::fs::create_dir_all(&dir_path);
                                let dest = unique_file_path(&dir_path, &file_name);
                                let mut wide: Vec<u16> = dest
                                    .to_string_lossy()
                                    .encode_utf16()
                                    .chain(std::iter::once(0))
                                    .collect();
                                let _ = args.SetResultFilePath(PCWSTR::from_raw(wide.as_mut_ptr()));
                                let _ = args.SetHandled(true);
                                Some(dest)
                            };

                            if let Some(dest_path) = final_dest {
                                if let Ok(op) = args.DownloadOperation() {
                                    let dl_id = format!(
                                        "{}",
                                        std::time::SystemTime::now()
                                            .duration_since(std::time::UNIX_EPOCH)
                                            .map(|d| d.as_nanos())
                                            .unwrap_or(0)
                                    );
                                    let mut uri_pw = PWSTR::null();
                                    let dl_url = if op.Uri(&mut uri_pw).is_ok() {
                                        take_pwstr(uri_pw)
                                    } else {
                                        String::new()
                                    };
                                    let mut total_bytes: i64 = 0;
                                    let _ = op.TotalBytesToReceive(&mut total_bytes);
                                    let display_name = dest_path
                                        .file_name()
                                        .and_then(|n| n.to_str())
                                        .unwrap_or(&file_name)
                                        .to_string();
                                    let dest_str = dest_path.to_string_lossy().to_string();

                                    downloads::register_active_operation(dl_id.clone(), op.clone());
                                    downloads::register_download(
                                        &dl_app,
                                        dl_id.clone(),
                                        display_name,
                                        dest_str,
                                        dl_url,
                                        total_bytes,
                                    );

                                    let last_emit = Arc::new(Mutex::new(
                                        std::time::Instant::now()
                                            .checked_sub(std::time::Duration::from_secs(1))
                                            .unwrap_or_else(std::time::Instant::now),
                                    ));
                                    let progress_app = dl_app.clone();
                                    let progress_id = dl_id.clone();
                                    let mut br_token: i64 = 0;
                                    let br_handler = BytesReceivedChangedEventHandler::create(
                                        Box::new(move |op_opt, _args| {
                                            let Some(op_ref) = op_opt else {
                                                return Ok(());
                                            };
                                            let should_emit = last_emit
                                                .lock()
                                                .map(|mut ts| {
                                                    if ts.elapsed().as_millis() >= 100 {
                                                        *ts = std::time::Instant::now();
                                                        true
                                                    } else {
                                                        false
                                                    }
                                                })
                                                .unwrap_or(true);
                                            if !should_emit {
                                                return Ok(());
                                            }
                                            let mut received: i64 = 0;
                                            let mut total: i64 = 0;
                                            let _ = op_ref.BytesReceived(&mut received);
                                            let _ = op_ref.TotalBytesToReceive(&mut total);
                                            downloads::update_download_progress(
                                                &progress_app,
                                                &progress_id,
                                                received,
                                                total,
                                            );
                                            Ok(())
                                        }),
                                    );
                                    let _ = op.add_BytesReceivedChanged(&br_handler, &mut br_token);

                                    let state_app = dl_app.clone();
                                    let state_id = dl_id.clone();
                                    let mut st_token: i64 = 0;
                                    let st_handler = StateChangedEventHandler::create(Box::new(
                                        move |op_opt, _args| {
                                            let Some(op_ref) = op_opt else {
                                                return Ok(());
                                            };
                                            let mut dl_state = Default::default();
                                            if op_ref.State(&mut dl_state).is_err() {
                                                return Ok(());
                                            }
                                            if dl_state == COREWEBVIEW2_DOWNLOAD_STATE_COMPLETED {
                                                let mut received: i64 = 0;
                                                let mut total: i64 = 0;
                                                let _ = op_ref.BytesReceived(&mut received);
                                                let _ = op_ref.TotalBytesToReceive(&mut total);
                                                downloads::update_download_progress(
                                                    &state_app,
                                                    &state_id,
                                                    received,
                                                    total,
                                                );
                                                downloads::finish_download(
                                                    &state_app,
                                                    &state_id,
                                                    "completed",
                                                );
                                            } else if dl_state == COREWEBVIEW2_DOWNLOAD_STATE_INTERRUPTED {
                                                downloads::finish_download(
                                                    &state_app,
                                                    &state_id,
                                                    "interrupted",
                                                );
                                            }
                                            Ok(())
                                        },
                                    ));
                                    let _ = op.add_StateChanged(&st_handler, &mut st_token);
                                }
                            }
                            Ok(())
                        },
                    ));
                    let _ = core4.add_DownloadStarting(&dl_handler, &mut dl_token);
                }
            }
        }) {
            eprintln!("[Gemini Desktop] with_webview failed: {err:?}");
        }
    }

    Ok(gemini)
}

pub fn attach_secondary_webviews(
    app: &tauri::AppHandle,
    window: &tauri::Window,
    webview_dir: &std::path::Path,
    init_w: f64,
    init_h: f64,
    top_h: f64,
) -> tauri::Result<()> {
    #[cfg(windows)]
    let set_transparent = |wv: &tauri::Webview| {
        use webview2_com::Microsoft::Web::WebView2::Win32::{
            ICoreWebView2Controller2, COREWEBVIEW2_COLOR,
        };
        use windows_core::Interface;
        let transparent_bg = COREWEBVIEW2_COLOR {
            A: 0,
            R: 0,
            G: 0,
            B: 0,
        };
        let _ = wv.with_webview(move |pwv| unsafe {
            if let Ok(c2) = pwv.controller().cast::<ICoreWebView2Controller2>() {
                let _ = c2.SetDefaultBackgroundColor(transparent_bg);
            }
        });
    };
    #[cfg(not(windows))]
    let set_transparent = |_wv: &tauri::Webview| {};

    if app.get_webview("settings").is_none() {
        let settings_builder = WebviewBuilder::new("settings", WebviewUrl::App("settings.html".into()))
            .transparent(true)
            .background_color(Color(0, 0, 0, 0))
            .data_directory(webview_dir.to_path_buf());
        let settings_wv = window.add_child(
            settings_builder,
            LogicalPosition::new(0.0, top_h),
            LogicalSize::new(init_w.max(100.0), (init_h - top_h).max(100.0)),
        )?;
        let _ = settings_wv.hide();
        set_transparent(&settings_wv);
    }

    if app.get_webview("downloads").is_none() {
        let downloads_builder =
            WebviewBuilder::new("downloads", WebviewUrl::App("downloads.html".into()))
                .transparent(true)
                .background_color(Color(0, 0, 0, 0))
                .data_directory(webview_dir.to_path_buf());
        let downloads_wv = window.add_child(
            downloads_builder,
            LogicalPosition::new((init_w - 372.0).max(0.0), top_h + 4.0),
            LogicalSize::new(360.0, 420.0),
        )?;
        let _ = downloads_wv.hide();
        set_transparent(&downloads_wv);
    }

    if app.get_webview("toolbar_menu").is_none() {
        let toolbar_menu_builder =
            WebviewBuilder::new("toolbar_menu", WebviewUrl::App("toolbar_menu.html".into()))
                .transparent(true)
                .background_color(Color(0, 0, 0, 0))
                .data_directory(webview_dir.to_path_buf());
        let toolbar_menu_wv = window.add_child(
            toolbar_menu_builder,
            LogicalPosition::new((init_w - 256.0).max(0.0), top_h + 4.0),
            LogicalSize::new(244.0, 220.0),
        )?;
        let _ = toolbar_menu_wv.hide();
        set_transparent(&toolbar_menu_wv);
    }

    if app.get_webview("notifications").is_none() {
        let notif_builder =
            WebviewBuilder::new("notifications", WebviewUrl::App("notifications.html".into()))
                .transparent(true)
                .background_color(Color(0, 0, 0, 0))
                .data_directory(webview_dir.to_path_buf());
        let notif_wv = window.add_child(
            notif_builder,
            LogicalPosition::new(((init_w - 430.0) / 2.0).max(0.0), top_h + 6.0),
            LogicalSize::new(430.0, 120.0),
        )?;
        let _ = notif_wv.hide();
        set_transparent(&notif_wv);
    }

    Ok(())
}

pub fn sync_webview_profile_permissions(app: &tauri::AppHandle, settings: &settings::AppSettings) {
    #[cfg(windows)]
    {
        if let Some(gemini_wv) = app.get_webview("gemini") {
            let s = settings.clone();
            let _ = gemini_wv.with_webview(move |wv| unsafe {
                if let Ok(core) = wv.controller().CoreWebView2() {
                    apply_profile_permissions_core(&core, &s);
                }
            });
        }
    }
    #[cfg(not(windows))]
    {
        let _ = (app, settings);
    }
}
