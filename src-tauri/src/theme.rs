use serde::{Deserialize, Serialize};
use tauri::{
    AppHandle, Manager, PhysicalPosition, PhysicalSize, Position, Rect, Size, Theme, Window,
};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BlurRect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    pub r: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppearanceState {
    pub fancy_style: bool,
    pub backdrop_mode: String,
    pub flat_hex_color: String,
    pub flat_opacity: f64,
    pub theme_mode: String,
    pub gradient_opacity: f64,
    pub gradient_is_dark: bool,
    pub preview_open: bool,
    pub downloads_open: bool,
    pub toolbar_menu_kind: String,
    pub toolbar_menu_anchor_x: i32,
    pub toolbar_menu_height: i32,
    pub notifications_visible: bool,
    pub notifications_height: u32,
    pub notification_rects: Vec<BlurRect>,
}

impl Default for AppearanceState {
    fn default() -> Self {
        Self {
            fancy_style: true,
            backdrop_mode: "acrylic".to_string(),
            flat_hex_color: "#131314".to_string(),
            flat_opacity: 1.0,
            theme_mode: "system".to_string(),
            gradient_opacity: 0.85,
            gradient_is_dark: true,
            preview_open: false,
            downloads_open: false,
            toolbar_menu_kind: String::new(),
            toolbar_menu_anchor_x: 0,
            toolbar_menu_height: 220,
            notifications_visible: false,
            notifications_height: 0,
            notification_rects: Vec::new(),
        }
    }
}

pub fn is_window_dark(window: &Window) -> bool {
    window
        .theme()
        .map(|t| matches!(t, Theme::Dark))
        .unwrap_or(true)
}

#[cfg(windows)]
const NO_SYSMENU_SUBCLASS_ID: usize = 0x4745_4D01;

#[cfg(windows)]
unsafe extern "system" fn no_sysmenu_subclass_proc(
    hwnd: windows::Win32::Foundation::HWND,
    umsg: u32,
    wparam: windows::Win32::Foundation::WPARAM,
    lparam: windows::Win32::Foundation::LPARAM,
    uid_subclass: usize,
    _dw_ref_data: usize,
) -> windows::Win32::Foundation::LRESULT {
    use windows::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass};
    use windows::Win32::UI::WindowsAndMessaging::{
        SetWindowLongW, GWL_STYLE, STYLESTRUCT, WM_NCDESTROY, WM_STYLECHANGED, WM_STYLECHANGING,
        WS_SYSMENU,
    };

    match umsg {
        WM_STYLECHANGING => {
            if (wparam.0 as i32) == GWL_STYLE.0 && lparam.0 != 0 {
                let ss = &mut *(lparam.0 as *mut STYLESTRUCT);
                ss.styleNew &= !WS_SYSMENU.0;
            }
        }
        WM_STYLECHANGED => {
            if (wparam.0 as i32) == GWL_STYLE.0 && lparam.0 != 0 {
                let ss = &*(lparam.0 as *const STYLESTRUCT);
                if (ss.styleNew & WS_SYSMENU.0) != 0 {
                    SetWindowLongW(hwnd, GWL_STYLE, (ss.styleNew & !WS_SYSMENU.0) as i32);
                }
            }
        }
        WM_NCDESTROY => {
            let _ = RemoveWindowSubclass(hwnd, Some(no_sysmenu_subclass_proc), uid_subclass);
        }
        _ => {}
    }

    DefSubclassProc(hwnd, umsg, wparam, lparam)
}

#[cfg(windows)]
unsafe fn strip_sysmenu_hwnd(hwnd: windows::Win32::Foundation::HWND) {
    use windows::Win32::UI::WindowsAndMessaging::{
        GetWindowLongW, SetWindowLongW, SetWindowPos, GWL_STYLE, SWP_FRAMECHANGED, SWP_NOACTIVATE,
        SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, WS_SYSMENU,
    };
    let style = GetWindowLongW(hwnd, GWL_STYLE);
    if (style & (WS_SYSMENU.0 as i32)) != 0 {
        SetWindowLongW(hwnd, GWL_STYLE, style & !(WS_SYSMENU.0 as i32));
        let _ = SetWindowPos(
            hwnd,
            None,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
        );
    }
}

/// Prevents tao's `WindowFlags::apply_diff` (called on hide/show/minimize/maximize/pin)
/// from re-adding `WS_SYSMENU`, which makes Windows 11 DWM paint native caption buttons
/// over our custom titlebar controls.
pub fn install_no_sysmenu_subclass(window: &Window) {
    #[cfg(windows)]
    {
        use windows::Win32::Foundation::HWND;
        use windows::Win32::UI::Shell::SetWindowSubclass;

        let Ok(raw_hwnd) = window.hwnd() else {
            return;
        };
        let hwnd = HWND(raw_hwnd.0);
        unsafe {
            let _ = SetWindowSubclass(hwnd, Some(no_sysmenu_subclass_proc), NO_SYSMENU_SUBCLASS_ID, 0);
            strip_sysmenu_hwnd(hwnd);
        }
    }
    #[cfg(not(windows))]
    {
        let _ = window;
    }
}

fn is_hex_light(hex: &str) -> bool {
    let clean = hex.trim_start_matches('#');
    if clean.len() != 6 {
        return false;
    }
    let Ok(r) = u8::from_str_radix(&clean[0..2], 16) else {
        return false;
    };
    let Ok(g) = u8::from_str_radix(&clean[2..4], 16) else {
        return false;
    };
    let Ok(b) = u8::from_str_radix(&clean[4..6], 16) else {
        return false;
    };
    let luminance = (0.299 * (r as f64) + 0.587 * (g as f64) + 0.114 * (b as f64)) / 255.0;
    luminance > 0.58
}

pub fn apply_backdrop(window: &Window, state: &AppearanceState) {
    let win_clone = window.clone();
    let state_clone = state.clone();
    let _ = window.run_on_main_thread(move || {
        apply_backdrop_inner(&win_clone, &state_clone);
    });
}

fn apply_backdrop_inner(window: &Window, state: &AppearanceState) {
    #[cfg(windows)]
    {
        use std::mem::size_of;
        use windows::Win32::Foundation::HWND;
        use windows::Win32::Graphics::Dwm::{
            DwmExtendFrameIntoClientArea, DwmSetWindowAttribute, DWMSBT_MAINWINDOW, DWMSBT_NONE,
            DWMSBT_TABBEDWINDOW, DWMSBT_TRANSIENTWINDOW, DWMWA_SYSTEMBACKDROP_TYPE,
            DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND,
            DWM_SYSTEMBACKDROP_TYPE, DWM_WINDOW_CORNER_PREFERENCE,
        };
        use windows::Win32::UI::Controls::MARGINS;

        let Ok(raw_hwnd) = window.hwnd() else {
            return;
        };
        let hwnd = HWND(raw_hwnd.0);

        let use_dark = match state.backdrop_mode.as_str() {
            "gradient" => state.gradient_is_dark,
            _ => match state.theme_mode.as_str() {
                "light" => false,
                "dark" => true,
                _ => match state.backdrop_mode.as_str() {
                    "light" => false,
                    "dark" => true,
                    "flat" => !is_hex_light(&state.flat_hex_color),
                    _ => is_window_dark(window),
                },
            },
        };

        let backdrop = match state.backdrop_mode.as_str() {
            "acrylic" | "frosted" => DWMSBT_TRANSIENTWINDOW,
            "gradient" => {
                if state.gradient_opacity < 0.96 {
                    DWMSBT_TRANSIENTWINDOW
                } else {
                    DWMSBT_NONE
                }
            }
            "mica" => DWMSBT_MAINWINDOW,
            "mica_alt" => DWMSBT_TABBEDWINDOW,
            _ => DWMSBT_NONE,
        };

        unsafe {
            strip_sysmenu_hwnd(hwnd);

            // 1. Native Windows 11 rounded outer corners
            let corner = DWMWCP_ROUND;
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_WINDOW_CORNER_PREFERENCE,
                &corner as *const _ as *const _,
                size_of::<DWM_WINDOW_CORNER_PREFERENCE>() as u32,
            );

            // 2. Always set immersive dark mode explicitly BEFORE system backdrop
            let dark_val: u32 = if use_dark { 1 } else { 0 };
            let r2 = DwmSetWindowAttribute(
                hwnd,
                DWMWA_USE_IMMERSIVE_DARK_MODE,
                &dark_val as *const _ as *const _,
                size_of::<u32>() as u32,
            );

            // 3. Extend DWM frame into full client area (clean DirectComposition with WS_EX_NOREDIRECTIONBITMAP)
            let margins = MARGINS {
                cxLeftWidth: -1,
                cxRightWidth: -1,
                cyTopHeight: -1,
                cyBottomHeight: -1,
            };
            let _ = DwmExtendFrameIntoClientArea(hwnd, &margins);

            // 4. Apply exact Windows 11 system backdrop
            let r3 = DwmSetWindowAttribute(
                hwnd,
                DWMWA_SYSTEMBACKDROP_TYPE,
                &backdrop as *const _ as *const _,
                size_of::<DWM_SYSTEMBACKDROP_TYPE>() as u32,
            );

            eprintln!(
                "[Gemini Desktop] apply_backdrop: mode={}, use_dark={}, dwm_res={:?}/{:?}",
                state.backdrop_mode, use_dark, r2, r3
            );
        }
    }
}

pub fn sync_bounds_physical(app: &AppHandle, state: &AppearanceState, phys_w: u32, phys_h: u32) {
    if phys_w == 0 || phys_h == 0 {
        return;
    }

    let Some(window) = app.get_window("main") else {
        return;
    };

    let scale = window.scale_factor().unwrap_or(1.0);
    let top_px = (36.0 * scale).round() as i32;
    let pad_px = if state.fancy_style {
        (8.0 * scale).round() as i32
    } else {
        0
    };

    if let Some(shell) = app.get_webview("shell") {
        let _ = shell.set_bounds(Rect {
            position: Position::Physical(PhysicalPosition::new(0, 0)),
            size: Size::Physical(PhysicalSize::new(phys_w, phys_h)),
        });
    }

    if let Some(gemini) = app.get_webview("gemini") {
        let _ = gemini.show();
        let gw = (phys_w as i32 - pad_px * 2).max(100) as u32;
        let gh = (phys_h as i32 - top_px - pad_px).max(100) as u32;
        let _ = gemini.set_bounds(Rect {
            position: Position::Physical(PhysicalPosition::new(pad_px, top_px)),
            size: Size::Physical(PhysicalSize::new(gw, gh)),
        });
    }

    if let Some(settings_wv) = app.get_webview("settings") {
        if state.preview_open {
            let sh = (phys_h as i32 - top_px).max(100) as u32;
            let _ = settings_wv.set_bounds(Rect {
                position: Position::Physical(PhysicalPosition::new(0, top_px)),
                size: Size::Physical(PhysicalSize::new(phys_w, sh)),
            });
            let _ = settings_wv.show();
            let _ = settings_wv.set_focus();
        } else {
            let _ = settings_wv.hide();
        }
    }

    let mut dl_blur: Option<(f64, f64, f64, f64, u32)> = None;
    let mut tm_blur: Option<(f64, f64, f64, f64, u32)> = None;
    let mut notif_blurs: Vec<BlurRect> = Vec::new();

    if let Some(downloads_wv) = app.get_webview("downloads") {
        if state.downloads_open && !state.preview_open {
            let dw = (360.0 * scale).round() as i32;
            let max_dh = (phys_h as i32 - top_px - (16.0 * scale).round() as i32).max(120);
            let dh = ((460.0 * scale).round() as i32).min(max_dh);
            let margin_r = (12.0 * scale).round() as i32;
            let dx = (phys_w as i32 - dw - margin_r).max(0);
            let dy = top_px + (4.0 * scale).round() as i32;
            let _ = downloads_wv.set_bounds(Rect {
                position: Position::Physical(PhysicalPosition::new(dx, dy)),
                size: Size::Physical(PhysicalSize::new(dw as u32, dh as u32)),
            });
            let _ = downloads_wv.show();
            dl_blur = Some((
                (dx - pad_px) as f64 / scale,
                (dy - top_px) as f64 / scale,
                dw as f64 / scale,
                dh as f64 / scale,
                16,
            ));
        } else {
            let _ = downloads_wv.hide();
        }
    }

    if let Some(menu_wv) = app.get_webview("toolbar_menu") {
        if !state.toolbar_menu_kind.is_empty() && !state.preview_open {
            let logical_w = if state.toolbar_menu_kind == "perf" {
                292.0
            } else {
                244.0
            };
            let mw = (logical_w * scale).round() as i32;
            let max_mh = (phys_h as i32 - top_px - (16.0 * scale).round() as i32).max(80);
            let req_h = if state.toolbar_menu_height > 0 {
                state.toolbar_menu_height as f64
            } else {
                220.0
            };
            let mh = ((req_h * scale).round() as i32).clamp(48, max_mh);
            let pad_edge = (8.0 * scale).round() as i32;
            let anchor_phys = (state.toolbar_menu_anchor_x as f64 * scale).round() as i32;
            let desired_x = if anchor_phys > 0 {
                anchor_phys - mw
            } else {
                phys_w as i32 - mw - (12.0 * scale).round() as i32
            };
            let mx = desired_x.clamp(pad_edge, (phys_w as i32 - mw - pad_edge).max(pad_edge));
            let my = top_px + (4.0 * scale).round() as i32;
            let _ = menu_wv.set_bounds(Rect {
                position: Position::Physical(PhysicalPosition::new(mx, my)),
                size: Size::Physical(PhysicalSize::new(mw as u32, mh as u32)),
            });
            let _ = menu_wv.show();
            // .toolbar-menu-root has padding: 2px 4px 6px 4px
            tm_blur = Some((
                (mx - pad_px) as f64 / scale + 4.0,
                (my - top_px) as f64 / scale + 2.0,
                (mw as f64 / scale - 8.0).max(0.0),
                (mh as f64 / scale - 8.0).max(0.0),
                15,
            ));
        } else {
            let _ = menu_wv.hide();
        }
    }

    if let Some(notif_wv) = app.get_webview("notifications") {
        if state.notifications_visible && state.notifications_height > 0 {
            let nw = ((430.0 * scale).round() as i32).min((phys_w as i32 - (24.0 * scale).round() as i32).max(200));
            let max_nh = (phys_h as i32 - top_px - (24.0 * scale).round() as i32).max(40);
            let nh = ((state.notifications_height as f64 * scale).round() as i32).clamp(1, max_nh);
            let nx = ((phys_w as i32 - nw) / 2).max(0);
            let ny = top_px + (6.0 * scale).round() as i32;
            let _ = notif_wv.set_bounds(Rect {
                position: Position::Physical(PhysicalPosition::new(nx, ny)),
                size: Size::Physical(PhysicalSize::new(nw as u32, nh as u32)),
            });
            let _ = notif_wv.show();
            let base_x = (nx - pad_px) as f64 / scale;
            let base_y = (ny - top_px) as f64 / scale;
            let max_y = (nh as f64 / scale).max(0.0);
            for rect in &state.notification_rects {
                if rect.w <= 1.0 || rect.h <= 1.0 || rect.y >= max_y {
                    continue;
                }
                let clipped_h = rect.h.min((max_y - rect.y).max(0.0));
                if clipped_h <= 1.0 {
                    continue;
                }
                // Inset by 0.5px so the blur layer never bleeds past the card's rounded border.
                notif_blurs.push(BlurRect {
                    x: base_x + rect.x + 0.5,
                    y: base_y + rect.y + 0.5,
                    w: (rect.w - 1.0).max(0.0),
                    h: (clipped_h - 1.0).max(0.0),
                    r: (rect.r - 0.5).max(0.0),
                });
            }
        } else {
            let _ = notif_wv.hide();
        }
    }

    if let Some(gemini) = app.get_webview("gemini") {
        let fmt_rect = |opt: Option<(f64, f64, f64, f64, u32)>| -> String {
            match opt {
                Some((x, y, w, h, r)) if w > 0.0 && h > 0.0 => {
                    format!(r#"{{"x":{x:.1},"y":{y:.1},"w":{w:.1},"h":{h:.1},"r":{r}}}"#)
                }
                _ => "null".to_string(),
            }
        };
        let notif_json = {
            let parts: Vec<String> = notif_blurs
                .iter()
                .filter(|b| b.w > 0.0 && b.h > 0.0)
                .map(|b| {
                    format!(
                        r#"{{"x":{:.1},"y":{:.1},"w":{:.1},"h":{:.1},"r":{:.1}}}"#,
                        b.x, b.y, b.w, b.h, b.r
                    )
                })
                .collect();
            format!("[{}]", parts.join(","))
        };
        let payload = format!(
            r#"{{"downloads":{},"toolbar_menu":{},"notifications":{}}}"#,
            fmt_rect(dl_blur),
            fmt_rect(tm_blur),
            notif_json
        );
        let _ = gemini.eval(format!(
            "if (window.__geminiSetOverlayBlurs) window.__geminiSetOverlayBlurs({payload});"
        ));
    }
}

pub fn notify_shell_repaint(app: &AppHandle) {
    #[cfg(windows)]
    {
        if let Some(shell) = app.get_webview("shell") {
            let _ = shell.with_webview(|platform_wv| unsafe {
                let controller = platform_wv.controller();
                let _ = controller.NotifyParentWindowPositionChanged();
            });
        }
    }
    #[cfg(not(windows))]
    {
        let _ = app;
    }
}

pub fn sync_layout(app: &AppHandle, state: &AppearanceState, notify_fancy: bool) {
    let Some(window) = app.get_window("main") else {
        return;
    };

    if let Ok(phys) = window.inner_size() {
        sync_bounds_physical(app, state, phys.width, phys.height);
    }

    if notify_fancy {
        if let Some(gemini) = app.get_webview("gemini") {
            let _ = gemini.eval(format!(
                "window.__geminiSetFancy && window.__geminiSetFancy({});",
                state.fancy_style
            ));
        }
    }
}
