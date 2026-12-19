use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::App;

use crate::commands;
use crate::icons;
use crate::platform::{self, AppLifecycleState};
use crate::window_state;

pub fn setup_tray(app: &App, icon_id: &str) -> tauri::Result<()> {
    let toggle_item = MenuItem::with_id(app, "toggle", "Mostra / Nascondi Gemini", true, None::<&str>)?;
    let pin_item = MenuItem::with_id(
        app,
        "pin",
        "Sempre in primo piano (Ctrl+Shift+P)",
        true,
        None::<&str>,
    )?;
    let settings_item = MenuItem::with_id(app, "settings", "Impostazioni", true, None::<&str>)?;
    let separator = PredefinedMenuItem::separator(app)?;
    let quit_item = MenuItem::with_id(app, "quit", "Esci", true, None::<&str>)?;

    let menu = Menu::with_items(
        app,
        &[&toggle_item, &pin_item, &settings_item, &separator, &quit_item],
    )?;

    let icon = match icons::load_tray_icon(icon_id) {
        Ok(ic) => ic,
        Err(_) => match app.default_window_icon() {
            Some(ic) => ic.clone(),
            None => tauri::image::Image::from_bytes(include_bytes!("../icons/32x32.png"))?,
        },
    };

    TrayIconBuilder::with_id("main-tray")
        .icon(icon)
        .tooltip("Gemini Desktop")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "toggle" => {
                platform::toggle_main_from_tray(app);
            }
            "pin" => {
                let _ = commands::toggle_always_on_top_internal(app);
            }
            "settings" => {
                platform::open_settings_modal(app);
            }
            "quit" => {
                window_state::flush_window_state(app);
                if let Some(lifecycle) = tauri::Manager::try_state::<AppLifecycleState>(app) {
                    lifecycle
                        .quitting
                        .store(true, std::sync::atomic::Ordering::Relaxed);
                }
                app.exit(0);
            }
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                platform::toggle_main_from_tray(tray.app_handle());
            }
        })
        .build(app)?;

    Ok(())
}
