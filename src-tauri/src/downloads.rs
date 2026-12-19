use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter, Manager};

use crate::notifications::{self, NotificationAction, NotificationItem};

const MAX_HISTORY_ITEMS: usize = 100;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownloadItem {
    pub id: String,
    pub file_name: String,
    pub path: String,
    pub url: String,
    pub bytes_received: i64,
    pub total_bytes: i64,
    pub state: String, // "in_progress" | "completed" | "interrupted" | "canceled"
    pub started_at: u64,
    pub finished_at: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownloadsSummary {
    pub items: Vec<DownloadItem>,
    pub active_count: usize,
    pub aggregate_progress: Option<f64>,
}

pub struct DownloadsState(pub Mutex<Vec<DownloadItem>>);

#[cfg(windows)]
thread_local! {
    static ACTIVE_DOWNLOAD_OPS: std::cell::RefCell<
        std::collections::HashMap<
            String,
            webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2DownloadOperation,
        >,
    > = std::cell::RefCell::new(std::collections::HashMap::new());
}

fn now_unix_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

pub fn downloads_file_path() -> PathBuf {
    let base = std::env::var("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("."));
    base.join("Gemini Desktop").join("downloads.json")
}

pub fn load_history() -> Vec<DownloadItem> {
    let path = downloads_file_path();
    let Ok(raw) = fs::read_to_string(&path) else {
        return Vec::new();
    };
    let Ok(mut items) = serde_json::from_str::<Vec<DownloadItem>>(&raw) else {
        return Vec::new();
    };
    let mut changed = false;
    for item in &mut items {
        if item.state == "in_progress" {
            item.state = "interrupted".to_string();
            item.finished_at = Some(now_unix_ms());
            changed = true;
        }
    }
    if items.len() > MAX_HISTORY_ITEMS {
        items.truncate(MAX_HISTORY_ITEMS);
        changed = true;
    }
    if changed {
        let _ = save_history(&items);
    }
    items
}

pub fn save_history(items: &[DownloadItem]) -> Result<(), String> {
    let path = downloads_file_path();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let json = serde_json::to_string_pretty(items).map_err(|e| e.to_string())?;
    fs::write(&path, json).map_err(|e| e.to_string())
}

pub fn build_summary(items: &[DownloadItem]) -> DownloadsSummary {
    let mut active_count = 0usize;
    let mut total_all: i64 = 0;
    let mut received_all: i64 = 0;
    let mut has_unknown_total = false;

    for item in items {
        if item.state == "in_progress" {
            active_count += 1;
            if item.total_bytes > 0 {
                total_all = total_all.saturating_add(item.total_bytes);
                received_all =
                    received_all.saturating_add(item.bytes_received.clamp(0, item.total_bytes));
            } else {
                has_unknown_total = true;
            }
        }
    }

    let aggregate_progress = if active_count == 0 {
        None
    } else if has_unknown_total || total_all <= 0 {
        None
    } else {
        Some((received_all as f64 / total_all as f64).clamp(0.0, 1.0))
    };

    DownloadsSummary {
        items: items.to_vec(),
        active_count,
        aggregate_progress,
    }
}

pub fn get_summary(app: &AppHandle) -> DownloadsSummary {
    if let Some(state) = app.try_state::<DownloadsState>() {
        if let Ok(guard) = state.0.lock() {
            return build_summary(&guard);
        }
    }
    DownloadsSummary {
        items: Vec::new(),
        active_count: 0,
        aggregate_progress: None,
    }
}

fn emit_summary(app: &AppHandle, items: &[DownloadItem]) {
    let summary = build_summary(items);
    let _ = app.emit("downloads-updated", &summary);
}

fn format_bytes(bytes: i64) -> String {
    if bytes < 0 {
        return "0 B".to_string();
    }
    let b = bytes as f64;
    if b < 1024.0 {
        format!("{bytes} B")
    } else if b < 1024.0 * 1024.0 {
        format!("{:.1} KB", b / 1024.0)
    } else if b < 1024.0 * 1024.0 * 1024.0 {
        format!("{:.1} MB", b / (1024.0 * 1024.0))
    } else {
        format!("{:.2} GB", b / (1024.0 * 1024.0 * 1024.0))
    }
}

fn push_download_notification(app: &AppHandle, item: &DownloadItem) {
    let notif_id = format!("dl-{}", item.id);
    match item.state.as_str() {
        "in_progress" => {
            let (progress, indeterminate, msg) = if item.total_bytes > 0 {
                let ratio = (item.bytes_received as f64 / item.total_bytes as f64).clamp(0.0, 1.0);
                let pct = (ratio * 100.0).round() as u32;
                (
                    Some(ratio),
                    false,
                    format!(
                        "{} di {} ({pct}%)",
                        format_bytes(item.bytes_received),
                        format_bytes(item.total_bytes)
                    ),
                )
            } else {
                (
                    None,
                    true,
                    format!("{} scaricati...", format_bytes(item.bytes_received)),
                )
            };

            notifications::upsert_notification(
                app,
                NotificationItem {
                    id: notif_id,
                    kind: "download".to_string(),
                    title: item.file_name.clone(),
                    message: msg,
                    progress,
                    indeterminate,
                    sticky: true,
                    auto_dismiss_ms: None,
                    actions: vec![NotificationAction {
                        id: "cancel_download".to_string(),
                        label: "Annulla".to_string(),
                        variant: "secondary".to_string(),
                    }],
                    meta: serde_json::json!({
                        "downloadId": item.id,
                        "path": item.path,
                        "state": "in_progress"
                    }),
                },
            );
        }
        "completed" => {
            let size_label = if item.total_bytes > 0 {
                format!("Download completato • {}", format_bytes(item.total_bytes))
            } else if item.bytes_received > 0 {
                format!("Download completato • {}", format_bytes(item.bytes_received))
            } else {
                "Download completato".to_string()
            };

            let auto_dismiss_ms =
                notifications::configured_auto_dismiss_ms(app, "download_completed");
            notifications::upsert_notification(
                app,
                NotificationItem {
                    id: notif_id,
                    kind: "download".to_string(),
                    title: item.file_name.clone(),
                    message: size_label,
                    progress: Some(1.0),
                    indeterminate: false,
                    sticky: auto_dismiss_ms.is_none(),
                    auto_dismiss_ms,
                    actions: vec![
                        NotificationAction {
                            id: "open_file".to_string(),
                            label: "Apri".to_string(),
                            variant: "primary".to_string(),
                        },
                        NotificationAction {
                            id: "show_folder".to_string(),
                            label: "Cartella".to_string(),
                            variant: "secondary".to_string(),
                        },
                    ],
                    meta: serde_json::json!({
                        "downloadId": item.id,
                        "path": item.path,
                        "state": "completed"
                    }),
                },
            );
        }
        "canceled" => {
            let auto_dismiss_ms =
                notifications::configured_auto_dismiss_ms(app, "download_canceled");
            notifications::upsert_notification(
                app,
                NotificationItem {
                    id: notif_id,
                    kind: "download".to_string(),
                    title: item.file_name.clone(),
                    message: "Download annullato".to_string(),
                    progress: None,
                    indeterminate: false,
                    sticky: auto_dismiss_ms.is_none(),
                    auto_dismiss_ms,
                    actions: Vec::new(),
                    meta: serde_json::json!({
                        "downloadId": item.id,
                        "path": item.path,
                        "state": "canceled"
                    }),
                },
            );
        }
        _ => {
            let auto_dismiss_ms =
                notifications::configured_auto_dismiss_ms(app, "download_interrupted");
            notifications::upsert_notification(
                app,
                NotificationItem {
                    id: notif_id,
                    kind: "download".to_string(),
                    title: item.file_name.clone(),
                    message: "Download interrotto".to_string(),
                    progress: None,
                    indeterminate: false,
                    sticky: auto_dismiss_ms.is_none(),
                    auto_dismiss_ms,
                    actions: Vec::new(),
                    meta: serde_json::json!({
                        "downloadId": item.id,
                        "path": item.path,
                        "state": "interrupted"
                    }),
                },
            );
        }
    }
}

#[cfg(windows)]
pub fn register_active_operation(
    id: String,
    op: webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2DownloadOperation,
) {
    ACTIVE_DOWNLOAD_OPS.with(|map| {
        map.borrow_mut().insert(id, op);
    });
}

#[cfg(windows)]
pub fn remove_active_operation(id: &str) {
    ACTIVE_DOWNLOAD_OPS.with(|map| {
        map.borrow_mut().remove(id);
    });
}

pub fn register_download(
    app: &AppHandle,
    id: String,
    file_name: String,
    path: String,
    url: String,
    total_bytes: i64,
) {
    let item = DownloadItem {
        id,
        file_name,
        path,
        url,
        bytes_received: 0,
        total_bytes,
        state: "in_progress".to_string(),
        started_at: now_unix_ms(),
        finished_at: None,
    };

    if let Some(state) = app.try_state::<DownloadsState>() {
        if let Ok(mut guard) = state.0.lock() {
            guard.insert(0, item.clone());
            if guard.len() > MAX_HISTORY_ITEMS {
                guard.truncate(MAX_HISTORY_ITEMS);
            }
            let _ = save_history(&guard);
            emit_summary(app, &guard);
        }
    }
    push_download_notification(app, &item);
}

pub fn update_download_progress(
    app: &AppHandle,
    id: &str,
    bytes_received: i64,
    total_bytes: i64,
) {
    let updated_item = if let Some(state) = app.try_state::<DownloadsState>() {
        if let Ok(mut guard) = state.0.lock() {
            let mut found = None;
            if let Some(item) = guard.iter_mut().find(|d| d.id == id) {
                item.bytes_received = bytes_received.max(0);
                if total_bytes > 0 {
                    item.total_bytes = total_bytes;
                }
                found = Some(item.clone());
            }
            if found.is_some() {
                emit_summary(app, &guard);
            }
            found
        } else {
            None
        }
    } else {
        None
    };

    if let Some(item) = updated_item {
        if item.state == "in_progress" {
            push_download_notification(app, &item);
        }
    }
}

pub fn finish_download(app: &AppHandle, id: &str, final_state: &str) {
    #[cfg(windows)]
    remove_active_operation(id);

    let updated_item = if let Some(state) = app.try_state::<DownloadsState>() {
        if let Ok(mut guard) = state.0.lock() {
            let mut found = None;
            if let Some(item) = guard.iter_mut().find(|d| d.id == id) {
                if item.state != "in_progress" {
                    return;
                }
                item.state = final_state.to_string();
                if final_state == "completed" && item.total_bytes > 0 {
                    item.bytes_received = item.total_bytes;
                }
                item.finished_at = Some(now_unix_ms());
                found = Some(item.clone());
            }
            if found.is_some() {
                let _ = save_history(&guard);
                emit_summary(app, &guard);
            }
            found
        } else {
            None
        }
    } else {
        None
    };

    if let Some(item) = updated_item {
        if final_state == "completed" {
            let _ = app.emit("download-completed", &item);
        }
        push_download_notification(app, &item);
    }
}

pub fn cancel_active_download(app: &AppHandle, id: &str) -> Result<(), String> {
    let id_owned = id.to_string();
    let app_clone = app.clone();
    app.run_on_main_thread(move || {
        #[cfg(windows)]
        {
            let op_opt = ACTIVE_DOWNLOAD_OPS.with(|map| map.borrow().get(&id_owned).cloned());
            if let Some(op) = op_opt {
                unsafe {
                    let _ = op.Cancel();
                }
            }
        }
        finish_download(&app_clone, &id_owned, "canceled");
    })
    .map_err(|e| e.to_string())
}

pub fn remove_item(app: &AppHandle, id: &str) {
    if let Some(state) = app.try_state::<DownloadsState>() {
        if let Ok(mut guard) = state.0.lock() {
            guard.retain(|d| d.id != id);
            let _ = save_history(&guard);
            emit_summary(app, &guard);
        }
    }
}

pub fn clear_history(app: &AppHandle) {
    if let Some(state) = app.try_state::<DownloadsState>() {
        if let Ok(mut guard) = state.0.lock() {
            guard.retain(|d| d.state == "in_progress");
            let _ = save_history(&guard);
            emit_summary(app, &guard);
        }
    }
}

pub fn open_file(path: &str) -> Result<(), String> {
    if path.trim().is_empty() || !Path::new(path).exists() {
        return Err("File non trovato".to_string());
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        std::process::Command::new("cmd")
            .args(["/C", "start", "", path])
            .creation_flags(0x08000000)
            .spawn()
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

pub fn show_in_folder(path: &str) -> Result<(), String> {
    let normalized = path.trim().replace('/', "\\");
    let p = Path::new(&normalized);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        if p.exists() {
            // Explorer requires /select,"C:\path with spaces\file.ext" (not "/select,...").
            let raw = format!("/select,\"{normalized}\"");
            std::process::Command::new("explorer.exe")
                .raw_arg(raw)
                .spawn()
                .map_err(|e| e.to_string())?;
            return Ok(());
        } else if let Some(parent) = p.parent() {
            if parent.exists() {
                std::process::Command::new("explorer.exe")
                    .arg(parent)
                    .spawn()
                    .map_err(|e| e.to_string())?;
                return Ok(());
            }
        }
    }
    Err("Percorso non trovato".to_string())
}
