//! Volume / mute for the sounds of csgopremier.com.
//! The actual work happens in volume.js (injected into the site webview).

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, Runtime};

use crate::settings::{self, SettingsState};

pub const SCRIPT: &str = include_str!("volume.js");

#[derive(Clone, Serialize)]
pub struct VolumeState {
    pub volume: u8,
    pub muted: bool,
}

pub fn get<R: Runtime>(app: &AppHandle<R>) -> VolumeState {
    let s = settings::get(app);
    VolumeState {
        volume: s.volume.min(100),
        muted: s.muted,
    }
}

/// Push the current volume into the website.
pub fn apply<R: Runtime>(app: &AppHandle<R>) {
    let v = get(app);
    if let Some(site) = app.get_webview("site") {
        let _ = site.eval(format!(
            "window.__cspSetVolume && window.__cspSetVolume({}, {})",
            v.volume as f64 / 100.0,
            v.muted
        ));
    }
}

/// Change volume (title bar slider / settings) and save it.
pub fn set<R: Runtime>(app: &AppHandle<R>, volume: u8, muted: bool) -> Result<(), String> {
    let snapshot = {
        let state = app.state::<SettingsState>();
        let mut s = state.0.lock().unwrap();
        s.volume = volume.min(100);
        s.muted = muted;
        s.clone()
    };
    settings::persist(app, &snapshot)?;
    apply(app);
    let _ = app.emit("volume-changed", get(app));
    Ok(())
}
