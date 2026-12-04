//! Linux/WebKitGTK-Workarounds gegen „graues Fenster nach einiger Zeit“.
//!
//! 1. DMABUF-Renderer aus (bekanntes Problem v.a. mit NVIDIA, siehe tauri#9394) – passiert in main.rs.
//! 2. Stürzt der WebKit-Web-Prozess ab (Speicher, GPU, Treiber), bleibt die Ansicht grau.
//!    → Signal `web-process-terminated` abfangen und die Seite neu laden.
//! 3. Watchdog: Hängt der Web-Prozess > ~60 s, wird er beendet und neu geladen.

use std::{
    sync::{
        atomic::{AtomicU32, Ordering},
        Arc,
    },
    thread,
    time::Duration,
};
use tauri::{AppHandle, Manager, Runtime};
use webkit2gtk::{WebViewExt, WebProcessTerminationReason};

pub fn install_crash_recovery<R: Runtime>(app: &AppHandle<R>) {
    let Some(site) = app.get_webview("site") else { return };

    let _ = site.with_webview(|wv| {
        wv.inner().connect_web_process_terminated(|view, reason| {
            let why = match reason {
                WebProcessTerminationReason::Crashed => "abgestürzt",
                WebProcessTerminationReason::ExceededMemoryLimit => "Speicherlimit überschritten",
                WebProcessTerminationReason::TerminatedByApi => "vom Watchdog beendet",
                _ => "unbekannt",
            };
            eprintln!("[linux] WebKit-Web-Prozess beendet ({why}) – lade neu");
            view.reload();
        });
    });

    // Watchdog
    let app = app.clone();
    let strikes = Arc::new(AtomicU32::new(0));
    thread::spawn(move || loop {
        thread::sleep(Duration::from_secs(30));
        let Some(site) = app.get_webview("site") else { continue };
        let strikes = strikes.clone();
        let _ = site.with_webview(move |wv| {
            let view = wv.inner();
            if view.is_web_process_responsive() {
                strikes.store(0, Ordering::Relaxed);
            } else if strikes.fetch_add(1, Ordering::Relaxed) + 1 >= 2 {
                strikes.store(0, Ordering::Relaxed);
                eprintln!("[linux] Web-Prozess reagiert nicht mehr – starte neu");
                view.terminate_web_process(); // löst web-process-terminated → reload aus
            }
        });
    });
}
