//! The main window. It opens with the right theme from the first instant, so
//! nobody sees a flash of the other one.

use colibri_audio::settings::Theme;
use tauri::window::Color;
use tauri::{AppHandle, Manager, WebviewWindowBuilder};

const LABEL: &str = "main";
/// `--color-canvas` of each theme, in `src/lib/styles/tokens.css`.
const DARK: Color = Color(0x0b, 0x02, 0x16, 0xff);
const LIGHT: Color = Color(0xfb, 0xf8, 0xfd, 0xff);

pub fn open(app: &AppHandle, theme: Theme) -> tauri::Result<()> {
    let windows = &app.config().app.windows;
    let config = windows
        .iter()
        .find(|window| window.label == LABEL)
        .ok_or(tauri::Error::WindowNotFound)?;
    // `src/lib/theme.svelte.ts` takes over as soon as the interface starts.
    let is_light = match theme {
        Theme::Light => "true",
        Theme::Dark => "false",
        Theme::System => "matchMedia('(prefers-color-scheme: light)').matches",
    };
    let script = format!("document.documentElement.dataset.theme = {is_light} ? 'light' : 'dark';");

    WebviewWindowBuilder::from_config(app, config)?
        .theme(native(theme))
        .initialization_script(script)
        .build()?;
    paint_background(app)
}

/// Also changes what the system draws: title bar and file dialogs.
pub fn set_theme(app: &AppHandle, theme: Theme) -> tauri::Result<()> {
    if let Some(window) = app.get_webview_window(LABEL) {
        window.set_theme(native(theme))?;
    }
    paint_background(app)
}

/// What is seen before the page is drawn, or while the window grows.
fn paint_background(app: &AppHandle) -> tauri::Result<()> {
    let Some(window) = app.get_webview_window(LABEL) else {
        return Ok(());
    };
    let color = match window.theme()? {
        tauri::Theme::Light => LIGHT,
        _ => DARK,
    };
    window.set_background_color(Some(color))
}

/// `None` follows the system.
fn native(theme: Theme) -> Option<tauri::Theme> {
    match theme {
        Theme::System => None,
        Theme::Light => Some(tauri::Theme::Light),
        Theme::Dark => Some(tauri::Theme::Dark),
    }
}
