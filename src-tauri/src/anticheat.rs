//! Erkennen und Starten des CSPVerifier-Anti-Cheats.

use serde::Serialize;
use std::{
    path::PathBuf,
    sync::Mutex,
    thread,
    time::{Duration, Instant},
};
use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System};
use tauri::{AppHandle, Emitter, Manager, Runtime};
use tauri_plugin_notification::NotificationExt;

use crate::{
    i18n::{t, tf},
    settings, tray,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum AcState {
    /// Prozess läuft
    Running,
    /// Installiert, aber nicht gestartet
    Stopped,
    /// Gerade gestartet, Prozess noch nicht sichtbar
    Starting,
    /// Exe nicht gefunden
    Missing,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AcStatus {
    pub state: AcState,
    pub path: String,
}

#[derive(Default)]
pub struct AcRuntime {
    last: Option<AcState>,
    starting_since: Option<Instant>,
}

pub struct AcRuntimeState(pub Mutex<AcRuntime>);

/// Pfad zur csp-verifier.exe (Einstellung oder Standardpfad).
pub fn exe_path<R: Runtime>(app: &AppHandle<R>) -> PathBuf {
    let custom = settings::get(app).ac_path;
    if !custom.trim().is_empty() {
        return PathBuf::from(custom.trim());
    }
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .or_else(|| app.path().local_data_dir().ok())
        .unwrap_or_default();
    base.join("CSPVerifier").join("csp-verifier.exe")
}

fn is_running(sys: &mut System, exe: &PathBuf) -> bool {
    let Some(name) = exe.file_name() else {
        return false;
    };
    sys.refresh_processes_specifics(ProcessesToUpdate::All, true, ProcessRefreshKind::nothing());
    let wanted = name.to_string_lossy().to_lowercase();
    sys.processes()
        .values()
        .any(|p| p.name().to_string_lossy().to_lowercase() == wanted)
}

fn compute<R: Runtime>(app: &AppHandle<R>, sys: &mut System) -> AcStatus {
    let path = exe_path(app);
    let running = is_running(sys, &path);
    let rt = app.state::<AcRuntimeState>();
    let mut rt = rt.0.lock().unwrap();

    let state = if running {
        rt.starting_since = None;
        AcState::Running
    } else if !path.is_file() {
        AcState::Missing
    } else if rt
        .starting_since
        .is_some_and(|t| t.elapsed() < Duration::from_secs(20))
    {
        AcState::Starting
    } else {
        rt.starting_since = None;
        AcState::Stopped
    };

    AcStatus {
        state,
        path: path.to_string_lossy().into_owned(),
    }
}

/// Startet den Verifier. Falls Adminrechte nötig sind, über ShellExecute (UAC-Dialog).
pub fn start<R: Runtime>(app: &AppHandle<R>) -> Result<(), String> {
    let path = exe_path(app);
    if !path.is_file() {
        return Err(tf(app, "ac.notFound", &[("path", &path.display().to_string())]));
    }

    let mut cmd = std::process::Command::new(&path);
    if let Some(dir) = path.parent() {
        cmd.current_dir(dir);
    }

    match cmd.spawn() {
        Ok(_) => {}
        // 740 = ERROR_ELEVATION_REQUIRED → über die Shell starten, damit UAC fragt
        Err(e) if e.raw_os_error() == Some(740) => {
            tauri_plugin_opener::open_path(&path, None::<&str>).map_err(|e| e.to_string())?;
        }
        Err(e) => {
            log::error!("anti-cheat start failed ({}): {e}", path.display());
            return Err(tf(app, "ac.startFailed", &[("error", &e.to_string())]));
        }
    }

    app.state::<AcRuntimeState>().0.lock().unwrap().starting_since = Some(Instant::now());
    refresh_now(app);
    Ok(())
}

/// Sofortige Statusprüfung (z.B. nach Start-Klick).
pub fn refresh_now<R: Runtime>(app: &AppHandle<R>) -> AcStatus {
    let mut sys = System::new().expect("sysinfo");
    let status = compute(app, &mut sys);
    publish(app, &status, false);
    status
}

fn publish<R: Runtime>(app: &AppHandle<R>, status: &AcStatus, allow_notify: bool) {
    let prev = {
        let rt = app.state::<AcRuntimeState>();
        let mut rt = rt.0.lock().unwrap();
        rt.last.replace(status.state)
    };
    if prev == Some(status.state) {
        return;
    }
    log::info!("anti-cheat: {:?} -> {:?}", prev, status.state);

    let _ = app.emit("ac-status", status);
    tray::update_ac(app, status.state);

    // Warnung, wenn der Verifier unerwartet beendet wurde
    if allow_notify
        && prev == Some(AcState::Running)
        && status.state != AcState::Running
        && settings::get(app).ac_notify_on_stop
    {
        let _ = app
            .notification()
            .builder()
            .title(t(app, "ac.notifyTitle"))
            .body(t(app, "ac.notifyBody"))
            .show();
    }
}

/// Hintergrund-Thread: prüft alle 3 Sekunden den Status.
pub fn spawn_monitor<R: Runtime>(app: AppHandle<R>) {
    thread::spawn(move || {
        let Ok(mut sys) = System::new() else { return };

        let first = compute(&app, &mut sys);
        publish(&app, &first, false);

        loop {
            thread::sleep(Duration::from_secs(3));
            let status = compute(&app, &mut sys);
            publish(&app, &status, true);
        }
    });
}

/// Zuletzt gemeldeter Status (für Tray-Neuübersetzung).
pub fn last_state<R: Runtime>(app: &AppHandle<R>) -> Option<AcState> {
    app.state::<AcRuntimeState>().0.lock().unwrap().last
}

pub fn current<R: Runtime>(app: &AppHandle<R>) -> AcStatus {
    let mut sys = System::new().expect("sysinfo");
    compute(app, &mut sys)
}
