//! Übersetzungen für Tray, Benachrichtigungen und Fehlermeldungen.
//! Die Texte liegen in /locales/*.json und werden auch vom Frontend genutzt.

use serde_json::Value;
use std::sync::OnceLock;
use tauri::{AppHandle, Runtime};

use crate::settings;

pub const SUPPORTED: &[&str] = &["en", "de"];
pub const FALLBACK: &str = "en";

fn dict(lang: &str) -> &'static Value {
    static EN: OnceLock<Value> = OnceLock::new();
    static DE: OnceLock<Value> = OnceLock::new();
    match lang {
        "de" => DE.get_or_init(|| serde_json::from_str(include_str!("../../locales/de.json")).unwrap()),
        _ => EN.get_or_init(|| serde_json::from_str(include_str!("../../locales/en.json")).unwrap()),
    }
}

/// Systemsprache (z.B. "de-DE" → "de"), sonst Englisch.
pub fn system_lang() -> &'static str {
    let loc = sys_locale::get_locale().unwrap_or_default().to_lowercase();
    SUPPORTED
        .iter()
        .find(|l| loc.starts_with(*l))
        .copied()
        .unwrap_or(FALLBACK)
}

/// Aktive Sprache: Einstellung, oder bei "system" die Systemsprache.
pub fn lang<R: Runtime>(app: &AppHandle<R>) -> &'static str {
    let wanted = settings::get(app).language;
    SUPPORTED
        .iter()
        .find(|l| **l == wanted)
        .copied()
        .unwrap_or_else(system_lang)
}

fn lookup<'a>(v: &'a Value, key: &str) -> Option<&'a str> {
    key.split('.').try_fold(v, |acc, k| acc.get(k))?.as_str()
}

pub fn t<R: Runtime>(app: &AppHandle<R>, key: &str) -> String {
    lookup(dict(lang(app)), key)
        .or_else(|| lookup(dict(FALLBACK), key))
        .unwrap_or(key)
        .to_string()
}

/// Mit Platzhaltern: tf(app, "ac.notFound", &[("path", "C:\\...")])
pub fn tf<R: Runtime>(app: &AppHandle<R>, key: &str, vars: &[(&str, &str)]) -> String {
    let mut s = t(app, key);
    for (k, v) in vars {
        s = s.replace(&format!("{{{k}}}"), v);
    }
    s
}
