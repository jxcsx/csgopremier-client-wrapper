//! Linux/WebKitGTK-Workarounds.
//!
//! 1. DMABUF-Renderer aus (bekanntes Problem v.a. mit NVIDIA, siehe tauri#9394) – passiert in main.rs.
//! 2. Stürzt der WebKit-Web-Prozess ab (Speicher, GPU, fehlende GStreamer-Plugins …), bleibt
//!    die Ansicht grau → Seite neu laden, aber mit Bremse:
//!    - jedes weitere Neuladen wartet länger (0 s, 3 s, 10 s)
//!    - nach 4 Abstürzen innerhalb von 3 Minuten wird nicht mehr automatisch neu geladen,
//!      sondern eine Hinweisseite mit „Neu laden“-Button angezeigt (keine Endlosschleife).
//! 3. Watchdog: Hängt der Web-Prozess > ~2 Minuten, wird er beendet (zählt als Absturz).

use std::{
    sync::{Arc, Mutex},
    thread,
    time::{Duration, Instant},
};
use tauri::{AppHandle, Manager, Runtime};
use webkit2gtk::{glib, WebProcessTerminationReason, WebViewExt};

use crate::{i18n::t, window::SITE_URL};

const WINDOW: Duration = Duration::from_secs(180);
const MAX_CRASHES: usize = 4;
const DELAYS: [u64; 3] = [0, 3, 10];

#[derive(Default)]
struct CrashLog(Vec<Instant>);

impl CrashLog {
    /// Absturz merken, liefert die Anzahl im Zeitfenster.
    fn record(&mut self) -> usize {
        let now = Instant::now();
        self.0.retain(|t| now.duration_since(*t) < WINDOW);
        self.0.push(now);
        self.0.len()
    }
}

fn error_page<R: Runtime>(app: &AppHandle<R>) -> String {
    let esc = |s: String| s.replace('&', "&amp;").replace('<', "&lt;");
    format!(
        r#"<!doctype html><html><head><meta charset="utf-8"><style>
        html,body{{margin:0;height:100%;background:#0d0f14;color:#e7eaf0;
          font:14px system-ui,sans-serif;display:grid;place-items:center;text-align:center}}
        h1{{font-size:18px;margin:0 0 8px}} p{{color:#8a93a6;max-width:440px;line-height:1.5}}
        a{{display:inline-block;margin-top:14px;padding:9px 18px;border-radius:6px;
          background:#f5a524;color:#1a1203;font-weight:700;text-decoration:none}}
        </style></head><body><div>
        <h1>{title}</h1><p>{body}</p><a href="{url}">{button}</a>
        </div></body></html>"#,
        title = esc(t(app, "linux.crashTitle")),
        body = esc(t(app, "linux.crashBody")),
        button = esc(t(app, "linux.crashButton")),
        url = SITE_URL,
    )
}

pub fn install_crash_recovery<R: Runtime>(app: &AppHandle<R>) {
    let Some(site) = app.get_webview("site") else { return };
    let crashes = Arc::new(Mutex::new(CrashLog::default()));

    let handler_app = app.clone();
    let handler_crashes = crashes.clone();
    let _ = site.with_webview(move |wv| {
        wv.inner().connect_web_process_terminated(move |view, reason| {
            let why = match reason {
                WebProcessTerminationReason::Crashed => "crashed",
                WebProcessTerminationReason::ExceededMemoryLimit => "memory limit",
                WebProcessTerminationReason::TerminatedByApi => "watchdog",
                _ => "unknown",
            };
            let count = handler_crashes.lock().unwrap().record();
            eprintln!("[linux] WebKit web process terminated ({why}), #{count} in the last 3 min");

            if count >= MAX_CRASHES {
                eprintln!("[linux] too many crashes – showing error page instead of reloading");
                view.load_html(&error_page(&handler_app), Some("about:blank"));
                return;
            }

            let delay = DELAYS[(count - 1).min(DELAYS.len() - 1)];
            let view = view.clone();
            glib::timeout_add_seconds_local_once(delay as u32, move || view.reload());
        });
    });

    // Watchdog: 4 × 30 s nicht reagiert → beenden (löst web-process-terminated aus)
    let app = app.clone();
    let strikes = Arc::new(Mutex::new(0u32));
    thread::spawn(move || loop {
        thread::sleep(Duration::from_secs(30));
        let Some(site) = app.get_webview("site") else { continue };
        let strikes = strikes.clone();
        let _ = site.with_webview(move |wv| {
            let view = wv.inner();
            let mut s = strikes.lock().unwrap();
            if view.is_web_process_responsive() {
                *s = 0;
            } else {
                *s += 1;
                if *s >= 4 {
                    *s = 0;
                    eprintln!("[linux] web process unresponsive for ~2 min – restarting it");
                    view.terminate_web_process();
                }
            }
        });
    });
}
