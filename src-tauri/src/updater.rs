//! Auto-Update über GitHub Releases (latest.json, erzeugt von tauri-action).
//! Aktiv nur, wenn beim Build ein Public Key mitgegeben wurde (siehe README).

use serde::Serialize;
use std::{sync::Mutex, time::Duration};
use tauri::{AppHandle, Emitter, Manager, Runtime};
use tauri_plugin_updater::{Update, UpdaterExt};

use crate::{i18n::t, settings};

#[derive(Default)]
pub struct PendingUpdate(pub Mutex<Option<Update>>);

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfo {
    pub version: String,
    pub notes: Option<String>,
}

pub fn enabled<R: Runtime>(app: &AppHandle<R>) -> bool {
    // Unter Linux kann der Updater nur AppImages ersetzen (.deb-Installationen nicht)
    #[cfg(target_os = "linux")]
    if std::env::var_os("APPIMAGE").is_none() {
        return false;
    }
    app.config()
        .plugins
        .0
        .get("updater")
        .and_then(|u| u.get("pubkey"))
        .and_then(|k| k.as_str())
        .is_some_and(|k| !k.trim().is_empty())
}

pub async fn check<R: Runtime>(app: &AppHandle<R>) -> Result<Option<UpdateInfo>, String> {
    if !enabled(app) {
        return Err(t(app, "errors.updatesDisabled"));
    }
    let update = app
        .updater()
        .map_err(|e| e.to_string())?
        .check()
        .await
        .map_err(|e| e.to_string())?;

    let info = update.as_ref().map(|u| UpdateInfo {
        version: u.version.clone(),
        notes: u.body.clone(),
    });
    *app.state::<PendingUpdate>().0.lock().unwrap() = update;
    if let Some(i) = &info {
        let _ = app.emit("update-available", i);
    }
    Ok(info)
}

pub async fn install<R: Runtime>(app: &AppHandle<R>) -> Result<(), String> {
    let update = app
        .state::<PendingUpdate>()
        .0
        .lock()
        .unwrap()
        .take()
        .ok_or_else(|| t(app, "errors.noUpdate"))?;
    update
        .download_and_install(|_, _| {}, || {})
        .await
        .map_err(|e| e.to_string())?;
    app.restart();
}

/// Einmal kurz nach dem Start prüfen.
pub fn spawn_startup_check<R: Runtime>(app: AppHandle<R>) {
    if !enabled(&app) || !settings::get(&app).auto_update {
        return;
    }
    tauri::async_runtime::spawn(async move {
        tokio_sleep(Duration::from_secs(8)).await;
        if let Err(e) = check(&app).await {
            eprintln!("[updater] {e}");
        }
    });
}

async fn tokio_sleep(d: Duration) {
    let _ = tauri::async_runtime::spawn_blocking(move || std::thread::sleep(d)).await;
}
