//! Small log file: start-up info, warnings, errors and crashes (Rust panics).
//! Location: %LOCALAPPDATA%\com.jxcs.csgopremier\logs\csgopremier.log (Windows)
//!           ~/.local/share/com.jxcs.csgopremier/logs/csgopremier.log (Linux)
//! Max 512 KB, one old file is kept (csgopremier_<date>.log) – never grows endlessly.

use log::LevelFilter;
use tauri::{plugin::TauriPlugin, AppHandle, Manager, Runtime};
use tauri_plugin_log::{RotationStrategy, Target, TargetKind, TimezoneStrategy};
use tauri_plugin_opener::OpenerExt;

pub fn plugin<R: Runtime>() -> TauriPlugin<R> {
    tauri_plugin_log::Builder::new()
        .clear_targets()
        .target(Target::new(TargetKind::LogDir {
            file_name: Some("csgopremier".into()),
        }))
        .target(Target::new(TargetKind::Stderr))
        // only our own messages at "info", everything else only warnings/errors
        .level(LevelFilter::Warn)
        .level_for("csgopremier_lib", LevelFilter::Info)
        .level_for("tauri_plugin_updater", LevelFilter::Info)
        .max_file_size(512 * 1024)
        .rotation_strategy(RotationStrategy::KeepOne)
        .timezone_strategy(TimezoneStrategy::UseLocal)
        .build()
}

/// Write Rust panics (crashes) to the log, then run the default handler.
pub fn install_panic_hook() {
    let default = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let bt = std::backtrace::Backtrace::force_capture();
        log::error!("CRASH (panic): {info}\n{bt}");
        default(info);
    }));
}

pub fn log_startup<R: Runtime>(app: &AppHandle<R>) {
    log::info!(
        "CSGOPremier {} starting – {} {} – language {}",
        app.package_info().version,
        std::env::consts::OS,
        std::env::consts::ARCH,
        crate::i18n::lang(app),
    );
}

/// Open the log folder in Explorer / the file manager.
pub fn open_dir<R: Runtime>(app: &AppHandle<R>) -> Result<(), String> {
    let dir = app.path().app_log_dir().map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    app.opener()
        .open_path(dir.to_string_lossy(), None::<&str>)
        .map_err(|e| e.to_string())
}
