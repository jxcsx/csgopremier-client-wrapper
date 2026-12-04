// Prevents additional console window on Windows in release, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    // Linux: WebKitGTK-DMABUF-Renderer abschalten (graues/leeres Fenster v.a. mit NVIDIA,
    // siehe https://v2.tauri.app/develop/debug/linux-graphics/). Muss vor dem ersten Webview passieren.
    // Wer es testweise anders will, kann die Variable selbst setzen – dann wird nichts überschrieben.
    #[cfg(target_os = "linux")]
    if std::env::var_os("WEBKIT_DISABLE_DMABUF_RENDERER").is_none() {
        // SAFETY: Läuft als Allererstes in main, bevor andere Threads existieren.
        unsafe { std::env::set_var("WEBKIT_DISABLE_DMABUF_RENDERER", "1") };
    }

    csgopremier_lib::run()
}
