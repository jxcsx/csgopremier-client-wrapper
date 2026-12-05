//! Hauptfenster ohne Windows-Rahmen: oben eine lokale Titelleiste (eigener Webview),
//! darunter csgopremier.com in einem zweiten Webview. Die Website selbst bekommt
//! dadurch keinerlei Zugriff auf die App-Befehle.

use tauri::{
    webview::{NewWindowResponse, PageLoadEvent, WebviewBuilder},
    window::WindowBuilder,
    AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, Runtime, Url, WebviewUrl,
    WebviewWindowBuilder, Window, WindowEvent,
};
use tauri_plugin_opener::OpenerExt;
use tauri_plugin_window_state::{AppHandleExt, StateFlags, WindowExt};

use crate::{i18n::t, settings};

pub const SITE_URL: &str = "https://csgopremier.com/";
pub const TITLEBAR_HEIGHT: f64 = 38.0;

/// Diese Hosts dürfen Popups im Wrapper öffnen (Login-Flows).
const POPUP_ALLOW: &[&str] = &["steamcommunity.com", "discord.com", "accounts.google.com"];

fn is_own_host(url: &Url) -> bool {
    url.host_str()
        .is_some_and(|h| h == "csgopremier.com" || h.ends_with(".csgopremier.com"))
}

pub fn state_flags() -> StateFlags {
    StateFlags::all() - StateFlags::VISIBLE - StateFlags::DECORATIONS
}

pub fn create_main<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<()> {
    let window = WindowBuilder::new(app, "main")
        .title("CSGOPremier")
        .inner_size(1280.0, 760.0)
        .min_inner_size(1024.0, 640.0)
        .decorations(false)
        .shadow(true)
        .visible(false)
        .center()
        .build()?;

    let _ = window.restore_state(state_flags());

    let (w, h) = logical_size(&window);

    // 1) Titelleiste (lokal, hat Zugriff auf die App-Befehle)
    window.add_child(
        WebviewBuilder::new("titlebar", WebviewUrl::App("titlebar.html".into())),
        LogicalPosition::new(0.0, 0.0),
        LogicalSize::new(w, TITLEBAR_HEIGHT),
    )?;

    // 2) Die eigentliche Website (remote, ohne IPC-Rechte)
    let nav_app = app.clone();
    let popup_app = app.clone();
    let load_app = app.clone();
    let site = WebviewBuilder::new("site", WebviewUrl::External(SITE_URL.parse().unwrap()))
        // volume / mute for the sounds of the site (runs before the page's own scripts)
        .initialization_script(crate::volume::SCRIPT)
        .on_page_load(move |_webview, payload| {
            if payload.event() == PageLoadEvent::Finished {
                crate::volume::apply(&load_app);
            }
        })
        // steam://, discord:// usw. an das System weitergeben
        .on_navigation(move |url| match url.scheme() {
            "http" | "https" | "about" | "data" | "blob" => true,
            _ => {
                let _ = nav_app.opener().open_url(url.as_str(), None::<&str>);
                false
            }
        })
        // target="_blank"-Links im Standardbrowser öffnen
        .on_new_window(move |url, _features| {
            let host = url.host_str().unwrap_or_default();
            if POPUP_ALLOW.iter().any(|h| host == *h || host.ends_with(&format!(".{h}"))) {
                return NewWindowResponse::Allow;
            }
            if is_own_host(&url) {
                // Interne Links im selben Fenster öffnen
                if let Some(site) = popup_app.get_webview("site") {
                    let _ = site.navigate(url);
                }
            } else {
                let _ = popup_app.opener().open_url(url.as_str(), None::<&str>);
            }
            NewWindowResponse::Deny
        });

    window.add_child(
        site,
        LogicalPosition::new(0.0, TITLEBAR_HEIGHT),
        LogicalSize::new(w, (h - TITLEBAR_HEIGHT).max(1.0)),
    )?;

    let win = window.clone();
    window.on_window_event(move |event| match event {
        WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => {
            layout(&win);
            let _ = win.emit("window-maximized", win.is_maximized().unwrap_or(false));
        }
        WindowEvent::CloseRequested { api, .. } => {
            // Alt+F4 & Co. verhalten sich wie der Schließen-Button
            api.prevent_close();
            close_main(win.app_handle());
        }
        _ => {}
    });

    if !settings::get(app).start_minimized {
        window.show()?;
        let _ = window.set_focus();
    }
    Ok(())
}

fn logical_size<R: Runtime>(window: &Window<R>) -> (f64, f64) {
    let scale = window.scale_factor().unwrap_or(1.0);
    window
        .inner_size()
        .map(|s| {
            let l = s.to_logical::<f64>(scale);
            (l.width, l.height)
        })
        .unwrap_or((1280.0, 760.0))
}

/// Webviews an neue Fenstergröße anpassen.
fn layout<R: Runtime>(window: &Window<R>) {
    let (w, h) = logical_size(window);
    if w < 1.0 || h < 1.0 {
        return; // minimiert
    }
    if let Some(tb) = window.get_webview("titlebar") {
        let _ = tb.set_position(LogicalPosition::new(0.0, 0.0));
        let _ = tb.set_size(LogicalSize::new(w, TITLEBAR_HEIGHT));
    }
    if let Some(site) = window.get_webview("site") {
        let _ = site.set_position(LogicalPosition::new(0.0, TITLEBAR_HEIGHT));
        let _ = site.set_size(LogicalSize::new(w, (h - TITLEBAR_HEIGHT).max(1.0)));
    }
}

pub fn show_main<R: Runtime>(app: &AppHandle<R>) {
    if let Some(w) = app.get_window("main") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
    }
}

pub fn toggle_main<R: Runtime>(app: &AppHandle<R>) {
    if let Some(w) = app.get_window("main") {
        let visible = w.is_visible().unwrap_or(false) && !w.is_minimized().unwrap_or(false);
        if visible && w.is_focused().unwrap_or(false) {
            let _ = w.hide();
        } else {
            show_main(app);
        }
    }
}

pub fn close_main<R: Runtime>(app: &AppHandle<R>) {
    let _ = app.save_window_state(state_flags());
    if settings::get(app).close_to_tray {
        if let Some(w) = app.get_window("main") {
            let _ = w.hide();
        }
        if let Some(p) = app.get_webview_window("panel") {
            let _ = p.close();
        }
    } else {
        quit(app);
    }
}

pub fn quit<R: Runtime>(app: &AppHandle<R>) {
    let _ = app.save_window_state(state_flags());
    app.exit(0);
}

/// Panel-Fenster (Statistiken / Einstellungen / Info) öffnen oder fokussieren.
pub fn open_panel<R: Runtime>(app: &AppHandle<R>, tab: Option<String>) -> tauri::Result<()> {
    let tab = tab.unwrap_or_else(|| "stats".into());
    if let Some(p) = app.get_webview_window("panel") {
        let _ = p.emit("panel-tab", &tab);
        let _ = p.unminimize();
        p.show()?;
        p.set_focus()?;
        return Ok(());
    }
    WebviewWindowBuilder::new(
        app,
        "panel",
        WebviewUrl::App(format!("panel.html?tab={tab}").into()),
    )
    .title(t(app, "panel.windowTitle"))
    .inner_size(480.0, 680.0)
    .min_inner_size(420.0, 520.0)
    .decorations(false)
    .shadow(true)
    .center()
    .build()?;
    Ok(())
}

/// Befehl an die Website (Zurück/Vor/Neu laden/Startseite).
pub fn site_nav<R: Runtime>(app: &AppHandle<R>, action: &str) -> Result<(), String> {
    let site = app.get_webview("site").ok_or("Website-Webview fehlt")?;
    match action {
        "back" => site.eval("history.back()"),
        "forward" => site.eval("history.forward()"),
        "reload" => site.reload(),
        "home" => site.navigate(SITE_URL.parse().unwrap()),
        _ => return Err(format!("Unbekannte Aktion: {action}")),
    }
    .map_err(|e| e.to_string())
}
