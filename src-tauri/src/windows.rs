use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

pub const DASHBOARD: &str = "dashboard";
pub const QUICK_ACCESS: &str = "quick-access";
pub const QUICK_SAVE: &str = "quick-save";

fn win(app: &AppHandle, label: &str) -> Option<WebviewWindow> {
    app.get_webview_window(label)
}

/// Windows 11 leaves borderless windows square-cornered unless the app opts in, so ask DWM
/// for rounded corners on the spotlight popups.
fn round_corners(window: &WebviewWindow) {
    use std::ffi::c_void;
    use windows::Win32::Foundation::HWND;
    use windows::Win32::Graphics::Dwm::{
        DwmSetWindowAttribute, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND,
    };

    let Ok(handle) = window.hwnd() else { return };
    let preference = DWMWCP_ROUND;
    unsafe {
        let _ = DwmSetWindowAttribute(
            HWND(handle.0 as *mut c_void),
            DWMWA_WINDOW_CORNER_PREFERENCE,
            &preference as *const _ as *const c_void,
            std::mem::size_of_val(&preference) as u32,
        );
    }
}

/// The dashboard is also built lazily and, unlike the popups, fully destroyed when closed
/// (rather than hidden) so an idle, tray-only Hush holds no WebView2 renderer at all — closing
/// it back to the tray actually frees that memory, at the cost of a brief reload next time.
pub fn show_dashboard(app: &AppHandle) {
    let window = match win(app, DASHBOARD) {
        Some(w) => w,
        None => WebviewWindowBuilder::new(app, DASHBOARD, WebviewUrl::App("index-dashboard.html".into()))
            .title("Hush")
            .inner_size(1120.0, 720.0)
            .min_inner_size(860.0, 560.0)
            .center()
            .shadow(true)
            .visible(false)
            .build()
            .expect("failed to build dashboard window"),
    };
    let _ = window.show();
    let _ = window.unminimize();
    let _ = window.set_focus();
}

pub fn hide(app: &AppHandle, label: &str) {
    if let Some(w) = win(app, label) {
        let _ = w.hide();
    }
}

/// Lets a popup shrink/grow to exactly the height its content needs, spotlight-style, instead
/// of leaving dead space below a short result list. Width is left untouched.
pub fn set_height(app: &AppHandle, label: &str, height: f64) {
    let Some(w) = win(app, label) else { return };
    let scale = w.scale_factor().unwrap_or(1.0);
    let Ok(size) = w.inner_size() else { return };
    let logical_width = size.width as f64 / scale;
    let height = height.clamp(120.0, 720.0);
    let _ = w.set_size(tauri::LogicalSize::new(logical_width, height));
}

/// Utility popups (quick-access, quick-save) are built lazily on first use rather than at
/// startup, so the two extra WebView2 renderer processes only exist once you actually open one.
fn get_or_create_popup(
    app: &AppHandle,
    label: &'static str,
    url: &str,
    title: &str,
    width: f64,
    height: f64,
) -> WebviewWindow {
    if let Some(w) = win(app, label) {
        return w;
    }

    let window = WebviewWindowBuilder::new(app, label, WebviewUrl::App(url.into()))
        .title(title)
        .inner_size(width, height)
        .resizable(false)
        .decorations(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .center()
        .shadow(true)
        .transparent(true)
        .visible(false)
        .build()
        .expect("failed to build popup window");

    round_corners(&window);
    // DWM-composited acrylic rather than a plain alpha window: the blur is done by the OS, so
    // the webview never has to composite half-transparent pixels itself (which is what produced
    // smeared/ghosted frames when this was a raw transparent window). Tint alpha kept high
    // (245/255) so the effect reads as a soft frosted edge, not a see-through wallpaper window —
    // the page's own near-opaque background does the rest of the work.
    let _ = window_vibrancy::apply_acrylic(&window, Some((10, 10, 13, 245)));

    let target = window.clone();
    window.on_window_event(move |event| {
        if let tauri::WindowEvent::Focused(false) = event {
            let _ = target.hide();
        }
    });

    window
}

fn toggle_popup(app: &AppHandle, label: &'static str, url: &str, title: &str, w: f64, h: f64, shown_event: &str) {
    let window = get_or_create_popup(app, label, url, title, w, h);
    let is_visible = window.is_visible().unwrap_or(false);
    if is_visible {
        let _ = window.hide();
    } else {
        let _ = window.center();
        let _ = window.show();
        let _ = window.set_focus();
        let _ = window.emit(shown_event, ());
    }
}

pub fn toggle_quick_access(app: &AppHandle) {
    toggle_popup(
        app,
        QUICK_ACCESS,
        "index-quick-access.html",
        "Hush — Quick Access",
        640.0,
        460.0,
        "qa-shown",
    );
}

pub fn toggle_quick_save(app: &AppHandle) {
    toggle_popup(
        app,
        QUICK_SAVE,
        "index-quick-save.html",
        "Hush — Quick Save",
        480.0,
        400.0,
        "qs-shown",
    );
}
