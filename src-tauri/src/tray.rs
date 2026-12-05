//! Tray-Icon mit Menü.

use tauri::{
    menu::{Menu, MenuItem, PredefinedMenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Manager, Runtime,
};

use crate::{anticheat, anticheat::AcState, i18n::t, window};

pub struct TrayItems<R: Runtime> {
    show: MenuItem<R>,
    ac: MenuItem<R>,
    panel: MenuItem<R>,
    quit: MenuItem<R>,
}

pub fn create<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<()> {
    let show = MenuItem::with_id(app, "show", t(app, "tray.open"), true, None::<&str>)?;
    let ac = MenuItem::with_id(app, "ac", t(app, "tray.acStart"), true, None::<&str>)?;
    let panel = MenuItem::with_id(app, "panel", t(app, "tray.panel"), true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", t(app, "tray.quit"), true, None::<&str>)?;
    let menu = Menu::with_items(
        app,
        &[
            &show,
            &PredefinedMenuItem::separator(app)?,
            &ac,
            &panel,
            &PredefinedMenuItem::separator(app)?,
            &quit,
        ],
    )?;

    let mut builder = TrayIconBuilder::with_id("main")
        .tooltip("CSGOPremier")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "show" => window::show_main(app),
            "ac" => {
                if let Err(e) = anticheat::start(app) {
                    log::warn!("anti-cheat start from tray failed: {e}");
                }
            }
            "panel" => {
                // Fenster nicht direkt im Event-Handler erstellen (Deadlock unter Windows)
                let app = app.clone();
                tauri::async_runtime::spawn(async move {
                    let _ = window::open_panel(&app, None);
                });
            }
            "quit" => window::quit(app),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                window::toggle_main(tray.app_handle());
            }
        });

    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    builder.build(app)?;

    app.manage(TrayItems { show, ac, panel, quit });
    Ok(())
}

/// Tray-Tooltip und Menüeintrag an den Anti-Cheat-Status anpassen.
pub fn update_ac<R: Runtime>(app: &AppHandle<R>, state: AcState) {
    let (tooltip, text, enabled) = match state {
        AcState::Running => ("tray.tipRunning", "tray.acRunning", false),
        AcState::Starting => ("tray.tipStarting", "tray.acStarting", false),
        AcState::Stopped => ("tray.tipStopped", "tray.acStart", true),
        AcState::Missing => ("tray.tipMissing", "tray.acMissing", false),
    };
    if let Some(tray) = app.tray_by_id("main") {
        let _ = tray.set_tooltip(Some(t(app, tooltip)));
    }
    if let Some(items) = app.try_state::<TrayItems<R>>() {
        let _ = items.ac.set_text(t(app, text));
        let _ = items.ac.set_enabled(enabled);
    }
}

/// Nach Sprachwechsel alle Texte neu setzen.
pub fn retranslate<R: Runtime>(app: &AppHandle<R>) {
    if let Some(items) = app.try_state::<TrayItems<R>>() {
        let _ = items.show.set_text(t(app, "tray.open"));
        let _ = items.panel.set_text(t(app, "tray.panel"));
        let _ = items.quit.set_text(t(app, "tray.quit"));
    }
    if let Some(state) = anticheat::last_state(app) {
        update_ac(app, state);
    }
}
