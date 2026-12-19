use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::mpsc::Sender;
use std::sync::Mutex;
use tauri::{AppHandle, Emitter, Manager};

use crate::commands::SharedAppearance;
use crate::settings::SettingsState;
use crate::theme;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NotificationAction {
    pub id: String,
    pub label: String,
    pub variant: String, // "primary" | "secondary" | "danger"
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NotificationItem {
    pub id: String,
    pub kind: String, // "download" | "permission" | "update" | "info"
    pub title: String,
    pub message: String,
    pub progress: Option<f64>,
    pub indeterminate: bool,
    pub sticky: bool,
    pub auto_dismiss_ms: Option<u64>,
    pub actions: Vec<NotificationAction>,
    pub meta: serde_json::Value,
}

#[derive(Default)]
pub struct NotificationsState(pub Mutex<Vec<NotificationItem>>);

#[derive(Default)]
pub struct PendingScreenPermissions(pub Mutex<HashMap<String, Sender<bool>>>);

#[cfg(windows)]
thread_local! {
    static PENDING_WEBVIEW_PERMISSIONS: std::cell::RefCell<
        HashMap<
            String,
            (
                webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2PermissionRequestedEventArgs,
                webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Deferral,
                String,
            ),
        >,
    > = std::cell::RefCell::new(HashMap::new());
}

pub fn list_notifications(app: &AppHandle) -> Vec<NotificationItem> {
    if let Some(state) = app.try_state::<NotificationsState>() {
        if let Ok(guard) = state.0.lock() {
            return guard.clone();
        }
    }
    Vec::new()
}

/// Returns the configured auto-dismiss delay in milliseconds for a notification category.
/// Returns `None` when the user configured `0` seconds (notification stays visible until dismissed).
pub fn configured_auto_dismiss_ms(app: &AppHandle, category: &str) -> Option<u64> {
    let secs = app
        .try_state::<SettingsState>()
        .and_then(|st| {
            st.0.lock().ok().map(|s| match category {
                "download_completed" => s.notif_download_completed_secs,
                "download_error" | "download_canceled" | "download_interrupted" => {
                    s.notif_download_error_secs
                }
                "update" => s.notif_update_secs,
                _ => s.notif_info_secs,
            })
        })
        .unwrap_or(match category {
            "download_completed" | "download_error" | "download_canceled" | "download_interrupted" => 4,
            "update" => 7,
            _ => 5,
        });
    if secs == 0 {
        None
    } else {
        Some((secs as u64) * 1000)
    }
}

fn estimate_notifications_height(items: &[NotificationItem]) -> u32 {
    if items.is_empty() {
        return 0;
    }
    let slice = if items.len() > 3 {
        &items[items.len() - 3..]
    } else {
        items
    };
    let mut total: u32 = 10;
    for (idx, item) in slice.iter().enumerate() {
        if idx > 0 {
            total += 8;
        }
        let card_h = if !item.actions.is_empty() {
            if item.kind == "permission" {
                114
            } else {
                104
            }
        } else if item.kind == "download" {
            86
        } else {
            74
        };
        total += card_h;
    }
    total
}

fn sync_notifications_window(app: &AppHandle, items: &[NotificationItem]) {
    let visible = !items.is_empty();
    let est_height = estimate_notifications_height(items);

    let snapshot = app.try_state::<SharedAppearance>().and_then(|st| {
        st.lock().ok().map(|mut guard| {
            guard.notifications_visible = visible;
            if visible {
                // Ensure the overlay is shown immediately with sufficient height instead of
                // waiting on a hidden WebView2 requestAnimationFrame callback.
                if guard.notifications_height < est_height {
                    guard.notifications_height = est_height;
                }
            } else {
                guard.notifications_height = 0;
            }
            guard.clone()
        })
    });

    if let Some(snap) = snapshot {
        let app_clone = app.clone();
        let _ = app.run_on_main_thread(move || {
            theme::sync_layout(&app_clone, &snap, false);
        });
    }
}

fn emit_notifications(app: &AppHandle, items: &[NotificationItem]) {
    sync_notifications_window(app, items);
    let _ = app.emit_to("notifications", "notifications-updated", items);
}

pub fn upsert_notification(app: &AppHandle, item: NotificationItem) {
    let snapshot = if let Some(state) = app.try_state::<NotificationsState>() {
        if let Ok(mut guard) = state.0.lock() {
            if let Some(existing) = guard.iter_mut().find(|n| n.id == item.id) {
                *existing = item;
            } else {
                guard.push(item);
            }
            Some(guard.clone())
        } else {
            None
        }
    } else {
        None
    };

    if let Some(items) = snapshot {
        emit_notifications(app, &items);
    }
}

pub fn dismiss_notification(app: &AppHandle, id: &str) {
    // If user dismisses a permission notification via X, deny pending request cleanly.
    if let Some(req_id) = id.strip_prefix("perm-") {
        let _ = resolve_permission(app, req_id, "deny");
        return;
    }

    remove_notification_raw(app, id);
}

fn remove_notification_raw(app: &AppHandle, id: &str) {
    let snapshot = if let Some(state) = app.try_state::<NotificationsState>() {
        if let Ok(mut guard) = state.0.lock() {
            let prev_len = guard.len();
            guard.retain(|n| n.id != id);
            if guard.len() != prev_len {
                Some(guard.clone())
            } else {
                None
            }
        } else {
            None
        }
    } else {
        None
    };

    if let Some(items) = snapshot {
        emit_notifications(app, &items);
    }
}

fn permission_labels(perm_key: &str) -> (&'static str, &'static str) {
    match perm_key {
        "microphone" => (
            "Accesso al microfono",
            "Gemini chiede di utilizzare il microfono.",
        ),
        "camera" => (
            "Accesso alla fotocamera",
            "Gemini chiede di utilizzare la fotocamera.",
        ),
        "screen" => (
            "Condivisione schermo",
            "Gemini chiede di condividere lo schermo.",
        ),
        "clipboard" => (
            "Accesso agli appunti",
            "Gemini chiede di leggere gli appunti.",
        ),
        "notifications" => (
            "Notifiche del sito",
            "Gemini chiede di inviare notifiche desktop.",
        ),
        _ => ("Autorizzazione richiesta", "Gemini richiede un permesso."),
    }
}

pub fn show_permission_prompt(app: &AppHandle, request_id: &str, perm_key: &str) {
    let (title, message) = permission_labels(perm_key);
    upsert_notification(
        app,
        NotificationItem {
            id: format!("perm-{request_id}"),
            kind: "permission".to_string(),
            title: title.to_string(),
            message: message.to_string(),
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
            meta: serde_json::json!({
                "requestId": request_id,
                "permission": perm_key
            }),
        },
    );
}

#[cfg(windows)]
pub fn register_webview_permission(
    request_id: String,
    args: webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2PermissionRequestedEventArgs,
    deferral: webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Deferral,
    perm_key: String,
) {
    PENDING_WEBVIEW_PERMISSIONS.with(|map| {
        map.borrow_mut().insert(request_id, (args, deferral, perm_key));
    });
}

pub fn register_screen_permission(app: &AppHandle, request_id: String, tx: Sender<bool>) {
    if let Some(pending) = app.try_state::<PendingScreenPermissions>() {
        if let Ok(mut guard) = pending.0.lock() {
            guard.insert(request_id.clone(), tx);
        }
    }
    show_permission_prompt(app, &request_id, "screen");
}

fn persist_permission_allow(app: &AppHandle, perm_key: &str) {
    let updated = if let Some(settings_state) = app.try_state::<SettingsState>() {
        if let Ok(mut s) = settings_state.0.lock() {
            match perm_key {
                "microphone" => s.perm_microphone = "allow".to_string(),
                "camera" => s.perm_camera = "allow".to_string(),
                "screen" => s.perm_screen = "allow".to_string(),
                "clipboard" => s.perm_clipboard = "allow".to_string(),
                "notifications" => s.perm_notifications = "allow".to_string(),
                _ => return,
            }
            let _ = s.save();
            Some(s.clone())
        } else {
            None
        }
    } else {
        None
    };

    if let Some(settings) = updated {
        if perm_key == "screen" {
            if let Some(gemini_wv) = app.get_webview("gemini") {
                let payload = serde_json::json!({
                    "audioInputId": settings.audio_input_id,
                    "audioInputLabel": settings.audio_input_label,
                    "audioOutputId": settings.audio_output_id,
                    "audioOutputLabel": settings.audio_output_label,
                    "permScreen": settings.perm_screen,
                });
                let _ = gemini_wv.eval(format!(
                    "if (window.__geminiApplyAudioSettings) window.__geminiApplyAudioSettings({});",
                    payload
                ));
            }
        }
        let _ = app.emit("settings-updated", &settings);
    }
}

pub fn resolve_permission(app: &AppHandle, request_id: &str, decision: &str) -> Result<(), String> {
    let allow = decision == "allow_always" || decision == "allow_once";
    let persist_always = decision == "allow_always";

    remove_notification_raw(app, &format!("perm-{request_id}"));

    // Check pending screen capture request first
    let screen_tx = app.try_state::<PendingScreenPermissions>().and_then(|st| {
        st.0.lock().ok().and_then(|mut guard| guard.remove(request_id))
    });
    if let Some(tx) = screen_tx {
        if persist_always {
            persist_permission_allow(app, "screen");
        }
        let _ = tx.send(allow);
        return Ok(());
    }

    // Otherwise resolve deferred WebView2 PermissionRequested on main thread
    let req_owned = request_id.to_string();
    let app_clone = app.clone();
    app.run_on_main_thread(move || {
        #[cfg(windows)]
        {
            use webview2_com::Microsoft::Web::WebView2::Win32::{
                COREWEBVIEW2_PERMISSION_STATE_ALLOW, COREWEBVIEW2_PERMISSION_STATE_DENY,
            };

            let pending =
                PENDING_WEBVIEW_PERMISSIONS.with(|map| map.borrow_mut().remove(&req_owned));
            if let Some((args, deferral, perm_key)) = pending {
                if persist_always {
                    persist_permission_allow(&app_clone, &perm_key);
                }
                let state = if allow {
                    COREWEBVIEW2_PERMISSION_STATE_ALLOW
                } else {
                    COREWEBVIEW2_PERMISSION_STATE_DENY
                };
                unsafe {
                    let _ = args.SetState(state);
                    let _ = deferral.Complete();
                }
            }
        }
        #[cfg(not(windows))]
        {
            let _ = (&app_clone, &req_owned, allow, persist_always);
        }
    })
    .map_err(|e| e.to_string())
}
