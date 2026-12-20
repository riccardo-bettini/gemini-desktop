use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct GradientDot {
    pub x: f64,
    pub y: f64,
    pub color: String,
}

impl Default for GradientDot {
    fn default() -> Self {
        Self {
            x: 0.52,
            y: 0.24,
            color: "#1b1f4a".to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct GradientConfig {
    pub dots: Vec<GradientDot>,
    pub harmony: String, // "analogous" | "complementary" | "triadic" | "split" | "free"
    pub tone: String,    // "auto" | "light" | "dark"
    pub contrast: f64,   // 0.20 .. 1.00
    pub grain: f64,      // 0.00 .. 1.00
    pub angle: f64,
}

impl Default for GradientConfig {
    fn default() -> Self {
        Self {
            dots: vec![
                GradientDot {
                    x: 0.52,
                    y: 0.24,
                    color: "#1b1f4a".to_string(),
                },
                GradientDot {
                    x: 0.30,
                    y: 0.33,
                    color: "#163547".to_string(),
                },
                GradientDot {
                    x: 0.74,
                    y: 0.30,
                    color: "#3d1b3f".to_string(),
                },
            ],
            harmony: "analogous".to_string(),
            tone: "dark".to_string(),
            contrast: 0.85,
            grain: 0.18,
            angle: 135.0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ExternalAppShortcut {
    pub id: String,
    pub name: String,
    pub path: String,
    pub enabled: bool,
    #[serde(default)]
    pub builtin: bool,
    #[serde(default)]
    pub icon_data_url: Option<String>,
}

impl Default for ExternalAppShortcut {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: String::new(),
            path: String::new(),
            enabled: true,
            builtin: false,
            icon_data_url: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ToolbarItemConfig {
    pub id: String,
    pub visible: bool,
}

impl Default for ToolbarItemConfig {
    fn default() -> Self {
        Self {
            id: String::new(),
            visible: true,
        }
    }
}

pub const TOOLBAR_CANONICAL_IDS: [&str; 5] = ["apps", "view_mode", "perf", "downloads", "settings"];

pub fn default_toolbar_items() -> Vec<ToolbarItemConfig> {
    TOOLBAR_CANONICAL_IDS
        .iter()
        .map(|id| ToolbarItemConfig {
            id: (*id).to_string(),
            visible: true,
        })
        .collect()
}

pub fn default_external_apps() -> Vec<ExternalAppShortcut> {
    vec![ExternalAppShortcut {
        id: "antigravity".to_string(),
        name: "Antigravity".to_string(),
        path: String::new(),
        enabled: true,
        builtin: true,
        icon_data_url: None,
    }]
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppSettings {
    // Aspetto
    pub fancy_style: bool,
    pub backdrop_mode: String, // "none" | "acrylic" | "mica" | "mica_alt" | "frosted" | "glass" | "flat" | "gradient"
    pub flat_hex_color: String,
    #[serde(default = "default_flat_opacity")]
    pub flat_opacity: f64,     // 0.0 .. 1.0
    pub theme_mode: String,    // "system" | "light" | "dark"
    pub app_icon: String,      // "color" | "mono_light" | "mono_dark" | "tile_white"
    pub gradient: GradientConfig,

    // Generali
    pub autostart: bool,
    pub hide_on_close: bool,
    #[serde(default = "default_true")]
    pub auto_check_updates: bool,
    #[serde(default = "default_update_check_delay_secs")]
    pub update_check_delay_secs: u32,
    #[serde(default = "default_deep_freeze_minutes")]
    pub deep_freeze_minutes: u32,
    // Sviluppatore & gestione tray
    #[serde(default)]
    pub tray_always_active: bool,
    #[serde(default = "default_deep_freeze_seconds")]
    pub deep_freeze_seconds: u32,
    #[serde(default)]
    pub tray_network_enabled: bool,
    #[serde(default = "default_tray_network_block_seconds")]
    pub tray_network_block_seconds: u32,
    #[serde(default = "default_true")]
    pub respect_active_downloads: bool,
    #[serde(default = "default_true")]
    pub aggressive_ram_trim: bool,
    #[serde(default)]
    pub devtools_enabled: bool,
    #[serde(default)]
    pub debug_logging: bool,
    #[serde(default = "default_notif_download_completed_secs")]
    pub notif_download_completed_secs: u32,
    #[serde(default = "default_notif_download_error_secs")]
    pub notif_download_error_secs: u32,
    #[serde(default = "default_notif_info_secs")]
    pub notif_info_secs: u32,
    #[serde(default = "default_notif_update_secs")]
    pub notif_update_secs: u32,
    #[serde(default = "default_show_antigravity_btn")]
    pub show_antigravity_btn: bool,
    #[serde(default = "default_show_view_mode_btn")]
    pub show_view_mode_btn: bool,
    #[serde(default = "default_toolbar_items")]
    pub toolbar_items: Vec<ToolbarItemConfig>,
    #[serde(default)]
    pub show_view_mode_labels: bool,
    #[serde(default)]
    pub apps_always_in_menu: bool,
    #[serde(default = "default_external_apps")]
    pub external_apps: Vec<ExternalAppShortcut>,
    pub global_shortcut: String,
    pub disable_shortcut_fullscreen: bool,

    // Audio & Download
    pub audio_input_id: String,
    pub audio_input_label: String,
    pub audio_output_id: String,
    pub audio_output_label: String,
    pub download_mode: String, // "default" | "custom" | "ask"
    pub download_path: String,

    // Privacy e autorizzazioni ("ask" | "allow" | "deny")
    #[serde(default = "default_permission_ask", deserialize_with = "deserialize_permission_state")]
    pub perm_microphone: String,
    #[serde(default = "default_permission_ask", deserialize_with = "deserialize_permission_state")]
    pub perm_camera: String,
    #[serde(default = "default_permission_ask", deserialize_with = "deserialize_permission_state")]
    pub perm_screen: String,
    #[serde(default = "default_permission_ask", deserialize_with = "deserialize_permission_state")]
    pub perm_clipboard: String,
    #[serde(default = "default_permission_ask", deserialize_with = "deserialize_permission_state")]
    pub perm_notifications: String,
}

pub fn default_deep_freeze_minutes() -> u32 {
    3
}

pub fn default_deep_freeze_seconds() -> u32 {
    180
}

pub fn default_tray_network_block_seconds() -> u32 {
    60
}

pub fn default_true() -> bool {
    true
}

pub fn default_notif_download_completed_secs() -> u32 {
    4
}

pub fn default_notif_download_error_secs() -> u32 {
    4
}

pub fn default_notif_info_secs() -> u32 {
    5
}

pub fn default_notif_update_secs() -> u32 {
    7
}

pub fn default_update_check_delay_secs() -> u32 {
    10
}

pub fn normalize_developer_settings(settings: &mut AppSettings) -> bool {
    let mut changed = false;
    // Keep legacy deep_freeze_minutes roughly in sync for backwards compatibility
    let expected_mins = if settings.deep_freeze_seconds == 0 {
        0
    } else {
        (settings.deep_freeze_seconds + 59) / 60
    };
    if settings.deep_freeze_minutes != expected_mins {
        settings.deep_freeze_minutes = expected_mins;
        changed = true;
    }
    if !settings.tray_always_active && settings.tray_network_block_seconds > settings.deep_freeze_seconds {
        settings.tray_network_block_seconds = settings.deep_freeze_seconds;
        changed = true;
    }
    for secs in [
        &mut settings.notif_download_completed_secs,
        &mut settings.notif_download_error_secs,
        &mut settings.notif_info_secs,
        &mut settings.notif_update_secs,
    ] {
        if *secs > 120 {
            *secs = 120;
            changed = true;
        }
    }
    if settings.update_check_delay_secs > 300 {
        settings.update_check_delay_secs = 300;
        changed = true;
    }
    changed
}

pub fn default_permission_ask() -> String {
    "ask".to_string()
}

pub fn default_flat_opacity() -> f64 {
    1.0
}

pub fn default_show_antigravity_btn() -> bool {
    true
}

pub fn default_show_view_mode_btn() -> bool {
    true
}

pub fn normalize_permission(val: &str) -> &'static str {
    match val {
        "allow" => "allow",
        "deny" => "deny",
        _ => "ask",
    }
}

fn deserialize_permission_state<'de, D>(deserializer: D) -> Result<String, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let value = serde_json::Value::deserialize(deserializer)?;
    match value {
        serde_json::Value::String(s) => Ok(normalize_permission(&s).to_string()),
        // Migrate legacy boolean permission fields to "ask"
        serde_json::Value::Bool(_) => Ok("ask".to_string()),
        _ => Ok("ask".to_string()),
    }
}

pub fn normalize_download_mode(val: &str, download_path: &str) -> &'static str {
    match val {
        "default" => "default",
        "custom" => "custom",
        "ask" => "ask",
        "fixed" => {
            let def = default_download_dir();
            if download_path.trim().is_empty()
                || download_path.trim().eq_ignore_ascii_case(def.trim())
            {
                "default"
            } else {
                "custom"
            }
        }
        _ => "default",
    }
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            fancy_style: true,
            backdrop_mode: "acrylic".to_string(),
            flat_hex_color: "#131314".to_string(),
            flat_opacity: default_flat_opacity(),
            theme_mode: "system".to_string(),
            app_icon: crate::icons::DEFAULT_ICON.to_string(),
            gradient: GradientConfig::default(),

            autostart: false,
            hide_on_close: true,
            auto_check_updates: true,
            update_check_delay_secs: default_update_check_delay_secs(),
            deep_freeze_minutes: default_deep_freeze_minutes(),
            tray_always_active: false,
            deep_freeze_seconds: default_deep_freeze_seconds(),
            tray_network_enabled: false,
            tray_network_block_seconds: default_tray_network_block_seconds(),
            respect_active_downloads: true,
            aggressive_ram_trim: true,
            devtools_enabled: false,
            debug_logging: false,
            notif_download_completed_secs: default_notif_download_completed_secs(),
            notif_download_error_secs: default_notif_download_error_secs(),
            notif_info_secs: default_notif_info_secs(),
            notif_update_secs: default_notif_update_secs(),
            show_antigravity_btn: default_show_antigravity_btn(),
            show_view_mode_btn: default_show_view_mode_btn(),
            toolbar_items: default_toolbar_items(),
            show_view_mode_labels: false,
            apps_always_in_menu: false,
            external_apps: default_external_apps(),
            global_shortcut: "Ctrl+Alt+G".to_string(),
            disable_shortcut_fullscreen: true,

            audio_input_id: String::new(),
            audio_input_label: String::new(),
            audio_output_id: String::new(),
            audio_output_label: String::new(),
            download_mode: "default".to_string(),
            download_path: default_download_dir(),

            perm_microphone: default_permission_ask(),
            perm_camera: default_permission_ask(),
            perm_screen: default_permission_ask(),
            perm_clipboard: default_permission_ask(),
            perm_notifications: default_permission_ask(),
        }
    }
}

pub fn default_download_dir() -> String {
    if let Ok(userprofile) = std::env::var("USERPROFILE") {
        let mut p = PathBuf::from(userprofile);
        p.push("Downloads");
        p.push("Gemini Desktop");
        return p.to_string_lossy().to_string();
    }
    String::new()
}

pub fn settings_file_path() -> PathBuf {
    let base = std::env::var("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("."));
    base.join("Gemini Desktop").join("settings.json")
}

pub fn normalize_toolbar_and_apps(settings: &mut AppSettings) -> bool {
    let mut changed = false;

    // Canonicalize toolbar_items: keep valid unique IDs in order, append missing ones.
    let mut normalized_toolbar: Vec<ToolbarItemConfig> = Vec::with_capacity(TOOLBAR_CANONICAL_IDS.len());
    for item in settings.toolbar_items.drain(..) {
        if TOOLBAR_CANONICAL_IDS.contains(&item.id.as_str())
            && !normalized_toolbar.iter().any(|existing| existing.id == item.id)
        {
            normalized_toolbar.push(item);
        } else {
            changed = true;
        }
    }
    for id in TOOLBAR_CANONICAL_IDS {
        if !normalized_toolbar.iter().any(|existing| existing.id == id) {
            normalized_toolbar.push(ToolbarItemConfig {
                id: id.to_string(),
                visible: true,
            });
            changed = true;
        }
    }
    settings.toolbar_items = normalized_toolbar;

    // Canonicalize external_apps: always keep builtin "antigravity" and deduplicate IDs.
    let mut normalized_apps: Vec<ExternalAppShortcut> = Vec::with_capacity(settings.external_apps.len().max(1));
    let mut has_antigravity = false;
    for mut app in settings.external_apps.drain(..) {
        if app.id.trim().is_empty() {
            changed = true;
            continue;
        }
        if normalized_apps.iter().any(|existing| existing.id == app.id) {
            changed = true;
            continue;
        }
        if app.id == "antigravity" {
            has_antigravity = true;
            app.builtin = true;
            if app.name.trim().is_empty() {
                app.name = "Antigravity".to_string();
                changed = true;
            }
        } else {
            app.builtin = false;
            if app.path.trim().is_empty() {
                changed = true;
                continue;
            }
            if app.name.trim().is_empty() {
                app.name = std::path::Path::new(&app.path)
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("App")
                    .to_string();
                changed = true;
            }
        }
        normalized_apps.push(app);
    }
    if !has_antigravity {
        normalized_apps.insert(
            0,
            ExternalAppShortcut {
                id: "antigravity".to_string(),
                name: "Antigravity".to_string(),
                path: String::new(),
                enabled: settings.show_antigravity_btn,
                builtin: true,
                icon_data_url: None,
            },
        );
        changed = true;
    }
    settings.external_apps = normalized_apps;

    // Keep legacy booleans synchronized
    if let Some(ag) = settings.external_apps.iter().find(|a| a.id == "antigravity") {
        if settings.show_antigravity_btn != ag.enabled {
            settings.show_antigravity_btn = ag.enabled;
        }
    }
    if let Some(vm) = settings.toolbar_items.iter().find(|i| i.id == "view_mode") {
        if settings.show_view_mode_btn != vm.visible {
            settings.show_view_mode_btn = vm.visible;
        }
    }

    changed
}

impl AppSettings {
    pub fn load() -> Self {
        let path = settings_file_path();
        if let Ok(content) = fs::read_to_string(&path) {
            if let Ok(mut parsed) = serde_json::from_str::<AppSettings>(&content) {
                let mut migrated = false;
                if parsed.download_path.trim().is_empty() {
                    parsed.download_path = default_download_dir();
                    migrated = true;
                }
                let normalized_dl_mode =
                    normalize_download_mode(&parsed.download_mode, &parsed.download_path);
                if parsed.download_mode != normalized_dl_mode {
                    parsed.download_mode = normalized_dl_mode.to_string();
                    migrated = true;
                }
                if let Ok(raw) = serde_json::from_str::<serde_json::Value>(&content) {
                    for key in [
                        "perm_microphone",
                        "perm_camera",
                        "perm_screen",
                        "perm_clipboard",
                        "perm_notifications",
                    ] {
                        if let Some(v) = raw.get(key) {
                            if v.is_boolean() {
                                migrated = true;
                            }
                        } else {
                            migrated = true;
                        }
                    }

                    // Legacy migration into toolbar_items / external_apps
                    if raw.get("toolbar_items").is_none() {
                        if !parsed.show_view_mode_btn {
                            if let Some(vm) = parsed.toolbar_items.iter_mut().find(|i| i.id == "view_mode") {
                                vm.visible = false;
                            }
                        }
                        migrated = true;
                    }
                    if raw.get("external_apps").is_none() {
                        if !parsed.show_antigravity_btn {
                            if let Some(ag) = parsed.external_apps.iter_mut().find(|a| a.id == "antigravity") {
                                ag.enabled = false;
                            }
                        }
                        migrated = true;
                    }
                    // Legacy migration from deep_freeze_minutes -> deep_freeze_seconds
                    if raw.get("deep_freeze_seconds").is_none() {
                        if let Some(mins) = raw.get("deep_freeze_minutes").and_then(|v| v.as_u64()) {
                            parsed.deep_freeze_seconds = (mins as u32).saturating_mul(60);
                        } else {
                            parsed.deep_freeze_seconds = default_deep_freeze_seconds();
                        }
                        migrated = true;
                    }
                    if raw.get("tray_network_block_seconds").is_none() {
                        parsed.tray_network_block_seconds =
                            default_tray_network_block_seconds().min(parsed.deep_freeze_seconds);
                        migrated = true;
                    }
                }
                if normalize_developer_settings(&mut parsed) {
                    migrated = true;
                }
                if normalize_toolbar_and_apps(&mut parsed) {
                    migrated = true;
                }
                if migrated {
                    let _ = parsed.save();
                }
                return parsed;
            }
        }
        let def = Self::default();
        let _ = def.save();
        def
    }

    pub fn save(&self) -> Result<(), String> {
        let mut copy = self.clone();
        normalize_developer_settings(&mut copy);
        normalize_toolbar_and_apps(&mut copy);
        let path = settings_file_path();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let json = serde_json::to_string_pretty(&copy).map_err(|e| e.to_string())?;
        fs::write(&path, json).map_err(|e| e.to_string())
    }
}

pub struct SettingsState(pub Mutex<AppSettings>);
