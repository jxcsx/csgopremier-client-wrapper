//! Globaler Hotkey zum Ein-/Ausblenden des Fensters.

use tauri::{AppHandle, Runtime};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};

use crate::{i18n::tf, settings, window};

pub fn plugin<R: Runtime>() -> tauri::plugin::TauriPlugin<R> {
    tauri_plugin_global_shortcut::Builder::new()
        .with_handler(|app, _shortcut, event| {
            if event.state() == ShortcutState::Pressed {
                window::toggle_main(app);
            }
        })
        .build()
}

/// Hotkey aus den Einstellungen (neu) registrieren.
pub fn apply<R: Runtime>(app: &AppHandle<R>) -> Result<(), String> {
    let gs = app.global_shortcut();
    let _ = gs.unregister_all();
    let s = settings::get(app);
    if !s.hotkey_enabled || s.hotkey.trim().is_empty() {
        return Ok(());
    }
    let shortcut = s
        .hotkey
        .trim()
        .parse::<Shortcut>()
        .map_err(|e| tf(app, "errors.hotkeyInvalid", &[("hotkey", &s.hotkey), ("error", &e.to_string())]))?;
    gs.register(shortcut)
        .map_err(|e| tf(app, "errors.hotkeyTaken", &[("error", &e.to_string())]))
}

/// Prüft nur das Format, ohne zu registrieren.
pub fn validate<R: Runtime>(app: &AppHandle<R>, hotkey: &str) -> Result<(), String> {
    if hotkey.trim().is_empty() {
        return Ok(());
    }
    hotkey
        .trim()
        .parse::<Shortcut>()
        .map(|_| ())
        .map_err(|e| tf(app, "errors.hotkeyInvalid", &[("hotkey", hotkey), ("error", &e.to_string())]))
}
