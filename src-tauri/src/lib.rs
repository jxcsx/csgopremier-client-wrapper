mod anticheat;
mod hotkey;
mod i18n;
mod logging;
#[cfg(target_os = "linux")]
mod linux;
mod settings;
mod stats;
mod tray;
mod updater;
mod volume;
mod window;

use serde_json::Value;
use std::sync::Mutex;
use tauri::{AppHandle, Emitter, Manager, Window};

use anticheat::{AcRuntime, AcRuntimeState, AcStatus};
use settings::{Settings, SettingsState};

// ---------- Fenster ----------

#[tauri::command]
fn win_minimize(window: Window) {
    let _ = window.minimize();
}

#[tauri::command]
fn win_toggle_maximize(window: Window) {
    if window.is_maximized().unwrap_or(false) {
        let _ = window.unmaximize();
    } else {
        let _ = window.maximize();
    }
}

#[tauri::command]
fn win_is_maximized(window: Window) -> bool {
    window.is_maximized().unwrap_or(false)
}

/// Schließen-Button: Hauptfenster → Tray (oder beenden), Panel → schließen.
#[tauri::command]
fn win_close(app: AppHandle, window: Window) {
    if window.label() == "main" {
        window::close_main(&app);
    } else {
        let _ = window.close();
    }
}

#[tauri::command]
fn site_nav(app: AppHandle, action: String) -> Result<(), String> {
    window::site_nav(&app, &action)
}

/// Muss `async` sein: Fenster aus einem synchronen Command zu erstellen blockiert
/// unter Windows WebView2 → das neue Fenster bleibt weiß.
#[tauri::command]
async fn open_panel(app: AppHandle, tab: Option<String>) -> Result<(), String> {
    window::open_panel(&app, tab).map_err(|e| e.to_string())
}

// ---------- Anti-Cheat ----------

#[tauri::command]
fn ac_status(app: AppHandle) -> AcStatus {
    anticheat::current(&app)
}

#[tauri::command]
fn ac_start(app: AppHandle) -> Result<(), String> {
    anticheat::start(&app)
}

#[tauri::command]
fn ac_default_path(app: AppHandle) -> String {
    let base = std::env::var("LOCALAPPDATA").unwrap_or_else(|_| {
        app.path()
            .local_data_dir()
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default()
    });
    format!("{base}\\CSPVerifier\\csp-verifier.exe")
}

// ---------- Einstellungen ----------

#[tauri::command]
fn get_settings(app: AppHandle) -> Settings {
    settings::get(&app)
}

#[tauri::command]
fn save_settings(app: AppHandle, new_settings: Settings) -> Result<(), String> {
    hotkey::validate(&app, &new_settings.hotkey)?;
    settings::persist(&app, &new_settings)?;
    let old_lang = i18n::lang(&app);
    *app.state::<SettingsState>().0.lock().unwrap() = new_settings;
    volume::apply(&app);
    let _ = app.emit("volume-changed", volume::get(&app));

    // Sprache live umschalten
    let new_lang = i18n::lang(&app);
    if new_lang != old_lang {
        let _ = app.emit("locale-changed", new_lang);
        tray::retranslate(&app);
        if let Some(p) = app.get_webview_window("panel") {
            let _ = p.set_title(&i18n::t(&app, "panel.windowTitle"));
        }
    }

    hotkey::apply(&app)?;
    anticheat::refresh_now(&app);
    Ok(())
}

#[tauri::command]
fn get_locale(app: AppHandle) -> &'static str {
    i18n::lang(&app)
}

// ---------- Statistiken ----------

#[tauri::command]
async fn stats_overview(app: AppHandle, force: bool) -> Result<Value, String> {
    stats::overview(&app, force).await
}

// ---------- Updates ----------

#[tauri::command]
fn update_enabled(app: AppHandle) -> bool {
    updater::enabled(&app)
}

#[tauri::command]
async fn update_check(app: AppHandle) -> Result<Option<updater::UpdateInfo>, String> {
    updater::check(&app).await
}

#[tauri::command]
fn update_pending(app: AppHandle) -> Option<updater::UpdateInfo> {
    updater::pending(&app)
}

// ---------- Volume / logs ----------

#[tauri::command]
fn get_volume(app: AppHandle) -> volume::VolumeState {
    volume::get(&app)
}

#[tauri::command]
fn set_volume(app: AppHandle, volume: u8, muted: bool) -> Result<(), String> {
    volume::set(&app, volume, muted)
}

#[tauri::command]
fn open_log_dir(app: AppHandle) -> Result<(), String> {
    logging::open_dir(&app)
}

#[tauri::command]
async fn update_install(app: AppHandle) -> Result<(), String> {
    updater::install(&app).await
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        // muss als erstes Plugin registriert werden
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            window::show_main(app);
        }))
        .plugin(logging::plugin())
        .plugin(
            tauri_plugin_window_state::Builder::new()
                .with_state_flags(window::state_flags())
                .with_denylist(&["panel"])
                .skip_initial_state("main")
                .build(),
        )
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(hotkey::plugin())
        .manage(AcRuntimeState(Mutex::new(AcRuntime::default())))
        .manage(stats::StatsState::new())
        .manage(updater::PendingUpdate::default())
        .setup(|app| {
            logging::install_panic_hook();
            let handle = app.handle().clone();
            let loaded = settings::load(&handle);
            app.manage(SettingsState(Mutex::new(loaded)));
            logging::log_startup(&handle);

            window::create_main(&handle)?;
            #[cfg(target_os = "linux")]
            linux::install_crash_recovery(&handle);
            tray::create(&handle)?;

            if let Err(e) = hotkey::apply(&handle) {
                log::warn!("hotkey: {e}");
            }
            anticheat::spawn_monitor(handle.clone());
            updater::spawn_background_check(handle);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            win_minimize,
            win_toggle_maximize,
            win_is_maximized,
            win_close,
            site_nav,
            open_panel,
            ac_status,
            ac_start,
            ac_default_path,
            get_settings,
            save_settings,
            get_locale,
            stats_overview,
            update_enabled,
            update_check,
            update_install,
            update_pending,
            get_volume,
            set_volume,
            open_log_dir,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
