//! Auto-update via GitHub Releases (latest.json, created by tauri-action).
//! Only active when the build contains a public key (see README).
//!
//! - checks right after start and then every 6 hours
//! - the found update stays in memory, so a failed install can simply be retried
//! - the title bar asks for a pending update when it loads (no race with the event)

use serde::Serialize;
use std::{sync::Mutex, time::Duration};
use tauri::{AppHandle, Emitter, Manager, Runtime};
use tauri_plugin_notification::NotificationExt;
use tauri_plugin_updater::{Update, UpdaterExt};

use crate::{i18n::t, settings};

const RECHECK_EVERY: Duration = Duration::from_secs(6 * 60 * 60);

#[derive(Default)]
pub struct PendingUpdate(pub Mutex<Option<Update>>);

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfo {
    pub version: String,
    pub notes: Option<String>,
}

fn info(u: &Update) -> UpdateInfo {
    UpdateInfo {
        version: u.version.clone(),
        notes: u.body.clone().filter(|b| !b.trim().is_empty()),
    }
}

pub fn enabled<R: Runtime>(app: &AppHandle<R>) -> bool {
    app.config()
        .plugins
        .0
        .get("updater")
        .and_then(|u| u.get("pubkey"))
        .and_then(|k| k.as_str())
        .is_some_and(|k| !k.trim().is_empty())
}

/// Update found earlier (for the title bar on load).
pub fn pending<R: Runtime>(app: &AppHandle<R>) -> Option<UpdateInfo> {
    app.state::<PendingUpdate>().0.lock().unwrap().as_ref().map(info)
}

pub async fn check<R: Runtime>(app: &AppHandle<R>) -> Result<Option<UpdateInfo>, String> {
    if !enabled(app) {
        return Err(t(app, "errors.updatesDisabled"));
    }
    let result = async {
        app.updater()
            .map_err(|e| e.to_string())?
            .check()
            .await
            .map_err(|e| e.to_string())
    }
    .await;

    let update = match result {
        Ok(u) => u,
        Err(e) => {
            log::warn!("update check failed: {e}");
            return Err(e);
        }
    };

    let found = update.as_ref().map(info);
    match &found {
        Some(i) => log::info!("update available: {}", i.version),
        None => log::info!("no update available"),
    }
    *app.state::<PendingUpdate>().0.lock().unwrap() = update;
    if let Some(i) = &found {
        let _ = app.emit("update-available", i);
    }
    Ok(found)
}

pub async fn install<R: Runtime>(app: &AppHandle<R>) -> Result<(), String> {
    // clone instead of take → a failed install can be retried
    let update = app.state::<PendingUpdate>().0.lock().unwrap().clone();
    let update = match update {
        Some(u) => u,
        // nothing in memory (e.g. app restarted) → check again first
        None => {
            check(app).await?;
            app.state::<PendingUpdate>()
                .0
                .lock()
                .unwrap()
                .clone()
                .ok_or_else(|| t(app, "errors.noUpdate"))?
        }
    };

    log::info!("installing update {}", update.version);
    if let Err(e) = update.download_and_install(|_, _| {}, || {}).await {
        let msg = e.to_string();
        log::error!("update install failed: {msg}");
        let _ = app
            .notification()
            .builder()
            .title(t(app, "titlebar.updateFailed"))
            .body(&msg)
            .show();
        return Err(msg);
    }
    log::info!("update installed, restarting");
    app.restart();
}

/// Check right after start, then every few hours.
pub fn spawn_background_check<R: Runtime>(app: AppHandle<R>) {
    if !enabled(&app) {
        log::info!("updater disabled in this build (no public key)");
        return;
    }
    tauri::async_runtime::spawn(async move {
        sleep(Duration::from_secs(3)).await;
        loop {
            if settings::get(&app).auto_update {
                let _ = check(&app).await;
            }
            sleep(RECHECK_EVERY).await;
        }
    });
}

async fn sleep(d: Duration) {
    let _ = tauri::async_runtime::spawn_blocking(move || std::thread::sleep(d)).await;
}
