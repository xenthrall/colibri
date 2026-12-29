//! The windows. The main one has the whole interface. A panel can have its own:
//! an empty page that the interface of the main window opens and fills, so both
//! show the same thing without having to agree.
//!
//! They open with the right theme from the first instant, so nobody sees a
//! flash of the other one.

use colibri_audio::settings::{PanelWindow, Settings, Theme};
use tauri::utils::config::WebviewUrl;
use tauri::webview::{NewWindowFeatures, NewWindowResponse, PageLoadEvent};
use tauri::window::Color;
use tauri::{AppHandle, Emitter, Manager, Url, WebviewWindow, WebviewWindowBuilder, WindowEvent};

use crate::commands::App;

const LABEL: &str = "main";
const PANELS: [&str; 2] = ["editor", "mixer"];
/// Tells the interface that the empty page of a panel can be filled.
const READY: &str = "panel-ready";
/// Asks the interface to take a panel back, with its name.
const CLOSING: &str = "panel-closing";
const MIN_PANEL_SIZE: (f64, f64) = (480.0, 320.0);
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

    let handle = app.clone();
    let window = without_title_bar(WebviewWindowBuilder::from_config(app, config)?)
        .theme(native(theme))
        .initialization_script(script)
        .on_new_window(move |url, features| new_window(&handle, &url, features))
        .on_page_load(|window, page| {
            // Without the page that filled them, nobody would answer there.
            if page.event() == PageLoadEvent::Started {
                close_panels(window.app_handle());
            }
        })
        .build()?;
    let handle = app.clone();
    window.on_window_event(move |event| {
        if let WindowEvent::Destroyed = event {
            close_panels(&handle);
        }
    });
    allow_panels(&window)?;
    paint_background(&window)?;
    keep_shadow(&window)?;
    window.show()
}

type Builder<'a> = WebviewWindowBuilder<'a, tauri::Wry, AppHandle>;

/// `TopBar.svelte` does its work: it moves the window and has its buttons.
#[cfg(target_os = "windows")]
fn without_title_bar(window: Builder) -> Builder {
    window.decorations(false)
}

/// The buttons of the system stay, over the top bar.
#[cfg(target_os = "macos")]
fn without_title_bar(window: Builder) -> Builder {
    window
        .title_bar_style(tauri::TitleBarStyle::Overlay)
        .hidden_title(true)
}

/// `keep_shadow` does it.
#[cfg(target_os = "linux")]
fn without_title_bar(window: Builder) -> Builder {
    window
}

/// Without decorations, GTK also takes away the shadow and the edges that resize
/// the window. With an empty title bar, both stay. It must not be visible yet.
#[cfg(target_os = "linux")]
fn keep_shadow(window: &WebviewWindow) -> tauri::Result<()> {
    use gtk::prelude::GtkWindowExt;
    window
        .gtk_window()?
        .set_titlebar(Some(&gtk::EventBox::new()));
    Ok(())
}

#[cfg(not(target_os = "linux"))]
fn keep_shadow(_: &WebviewWindow) -> tauri::Result<()> {
    Ok(())
}

/// WebKitGTK only opens windows during a click, and the interface saves the
/// preference first. What can be opened is decided in `new_window`.
#[cfg(target_os = "linux")]
fn allow_panels(window: &WebviewWindow) -> tauri::Result<()> {
    window.with_webview(|webview| {
        use webkit2gtk::{SettingsExt, WebViewExt};
        if let Some(settings) = WebViewExt::settings(&webview.inner()) {
            settings.set_javascript_can_open_windows_automatically(true);
        }
    })
}

#[cfg(not(target_os = "linux"))]
fn allow_panels(_: &WebviewWindow) -> tauri::Result<()> {
    Ok(())
}

/// The interface only opens windows for its panels: `about:blank#mixer`.
fn new_window(
    app: &AppHandle,
    url: &Url,
    features: NewWindowFeatures,
) -> NewWindowResponse<tauri::Wry> {
    let panel = PANELS
        .into_iter()
        .find(|panel| url.scheme() == "about" && url.fragment() == Some(panel));
    let Some(panel) = panel else {
        return NewWindowResponse::Deny;
    };
    match open_panel(app, panel, url, features) {
        Ok(window) => NewWindowResponse::Create { window },
        Err(error) => {
            eprintln!("Al abrir la ventana: {error}");
            NewWindowResponse::Deny
        }
    }
}

fn open_panel(
    app: &AppHandle,
    panel: &'static str,
    url: &Url,
    features: NewWindowFeatures,
) -> tauri::Result<WebviewWindow> {
    let settings = app.state::<App>().studio().settings().clone();
    let PanelWindow { width, height, .. } = window_of(&settings, panel);
    let window = WebviewWindowBuilder::new(app, label(panel), WebviewUrl::External(url.clone()))
        .window_features(features)
        .theme(native(settings.theme))
        .inner_size(width.into(), height.into())
        .min_inner_size(MIN_PANEL_SIZE.0, MIN_PANEL_SIZE.1)
        .on_document_title_changed(|window, title| {
            let _ = window.set_title(&title);
        })
        .on_page_load(move |window, page| {
            // What was put there before is lost when the page finishes loading.
            if page.event() == PageLoadEvent::Finished {
                let _ = window.emit_to(LABEL, READY, panel);
            }
        })
        .build()?;
    let handle = app.clone();
    window.on_window_event(move |event| {
        // The interface puts the panel back in its place and then closes this.
        if let WindowEvent::CloseRequested { api, .. } = event
            && handle.emit_to(LABEL, CLOSING, panel).is_ok()
        {
            api.prevent_close();
        }
    });
    paint_background(&window)?;
    Ok(window)
}

fn window_of(settings: &Settings, panel: &str) -> PanelWindow {
    match panel {
        "editor" => settings.editor_window,
        _ => settings.mixer_window,
    }
}

fn label(panel: &str) -> String {
    format!("panel-{panel}")
}

pub fn close_panel(app: &AppHandle, panel: &str) -> tauri::Result<()> {
    match app.get_webview_window(&label(panel)) {
        Some(window) => window.destroy(),
        None => Ok(()),
    }
}

fn close_panels(app: &AppHandle) {
    for panel in PANELS {
        if let Err(error) = close_panel(app, panel) {
            eprintln!("Al cerrar la ventana: {error}");
        }
    }
}

/// Also changes what the system draws: title bar and file dialogs.
pub fn set_theme(app: &AppHandle, theme: Theme) -> tauri::Result<()> {
    for window in app.webview_windows().values() {
        window.set_theme(native(theme))?;
        paint_background(window)?;
    }
    Ok(())
}

/// What is seen before the page is drawn, or while the window grows.
fn paint_background(window: &WebviewWindow) -> tauri::Result<()> {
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
