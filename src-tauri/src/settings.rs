//! Persistente App-Einstellungen (JSON im App-Config-Ordner).

use serde::{Deserialize, Serialize};
use std::{fs, path::PathBuf, sync::Mutex};
use tauri::{AppHandle, Manager, Runtime};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    /// "system", "en" oder "de"
    pub language: String,

    // Sounds of the website: 0-100 + mute
    pub volume: u8,
    pub muted: bool,

    // Anti-Cheat
    pub ac_notify_on_stop: bool,
    /// Leer = Standardpfad (%LOCALAPPDATA%\CSPVerifier\csp-verifier.exe)
    pub ac_path: String,

    // Fenster
    pub close_to_tray: bool,
    pub start_minimized: bool,

    // Globaler Hotkey (Fenster ein-/ausblenden)
    pub hotkey_enabled: bool,
    pub hotkey: String,

    // Statistiken (csgopremier Public API)
    pub api_key: String,
    pub steam_id: String,

    // Updates
    pub auto_update: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            language: "system".into(),
            volume: 100,
            muted: false,
            ac_notify_on_stop: true,
            ac_path: String::new(),
            close_to_tray: true,
            start_minimized: false,
            hotkey_enabled: true,
            hotkey: "CommandOrControl+Shift+F10".into(),
            api_key: String::new(),
            steam_id: String::new(),
            auto_update: true,
        }
    }
}

pub struct SettingsState(pub Mutex<Settings>);

fn settings_path<R: Runtime>(app: &AppHandle<R>) -> Option<PathBuf> {
    app.path()
        .app_config_dir()
        .ok()
        .map(|d| d.join("settings.json"))
}

pub fn load<R: Runtime>(app: &AppHandle<R>) -> Settings {
    settings_path(app)
        .and_then(|p| fs::read_to_string(p).ok())
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn persist<R: Runtime>(app: &AppHandle<R>, settings: &Settings) -> Result<(), String> {
    let path = settings_path(app).ok_or("Kein Config-Ordner gefunden")?;
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let json = serde_json::to_string_pretty(settings).map_err(|e| e.to_string())?;
    fs::write(path, json).map_err(|e| e.to_string())
}

/// Kopie der aktuellen Einstellungen.
pub fn get<R: Runtime>(app: &AppHandle<R>) -> Settings {
    app.state::<SettingsState>().0.lock().unwrap().clone()
}
