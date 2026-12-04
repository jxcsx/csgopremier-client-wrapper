//! Statistiken über die csgopremier Public API.
//! Der API-Key bleibt lokal in den Einstellungen und wird nur aus Rust gesendet –
//! er landet nie in der Website oder im Frontend-Bundle.

use serde_json::{json, Value};
use std::{
    sync::Mutex,
    time::{Duration, Instant},
};
use tauri::{AppHandle, Manager, Runtime};

use crate::{
    i18n::{t, tf},
    settings,
};

const API: &str = "https://public-api.csgopremier.com/v1";
const CACHE_TTL: Duration = Duration::from_secs(60);

#[derive(Default)]
pub struct StatsCache {
    key: String,
    fetched: Option<Instant>,
    data: Option<Value>,
}

pub struct StatsState {
    pub cache: Mutex<StatsCache>,
    pub client: reqwest::Client,
}

impl StatsState {
    pub fn new() -> Self {
        let client = reqwest::Client::builder()
            .user_agent(concat!(
                "CSGOPremier-Desktop/",
                env!("CARGO_PKG_VERSION"),
                " (+https://github.com/jxcsx/csgopremier-client-wrapper)"
            ))
            .timeout(Duration::from_secs(15))
            .build()
            .expect("http client");
        Self {
            cache: Mutex::new(StatsCache::default()),
            client,
        }
    }
}

async fn get<R: Runtime>(
    app: &AppHandle<R>,
    client: &reqwest::Client,
    key: &str,
    path: &str,
) -> Result<Option<Value>, String> {
    let res = client
        .get(format!("{API}{path}"))
        .bearer_auth(key)
        .send()
        .await
        .map_err(|e| tf(app, "errors.network", &[("error", &e.to_string())]))?;

    let status = res.status().as_u16();
    if status == 404 {
        return Ok(None);
    }
    let body: Value = res.json().await.unwrap_or(Value::Null);
    if (200..300).contains(&status) {
        return Ok(body.get("data").cloned());
    }

    let code = body["error"]["code"].as_str().unwrap_or("");
    Err(match (status, code) {
        (401, _) => t(app, "errors.api401"),
        (403, _) => t(app, "errors.api403"),
        (429, "quota_exceeded") => t(app, "errors.quota"),
        (429, _) => t(app, "errors.rateLimited"),
        (503, _) => t(app, "errors.overloaded"),
        _ => {
            let unknown = t(app, "errors.unknown");
            tf(
                app,
                "errors.apiError",
                &[
                    ("status", &status.to_string()),
                    ("message", body["error"]["message"].as_str().unwrap_or(&unknown)),
                ],
            )
        }
    })
}

/// Profil, aktuelle Saison und letzte Matches in einem Rutsch.
pub async fn overview<R: Runtime>(app: &AppHandle<R>, force: bool) -> Result<Value, String> {
    let s = settings::get(app);
    if s.api_key.trim().is_empty() || s.steam_id.trim().is_empty() {
        return Err("not_configured".into());
    }
    let cache_key = format!("{}|{}", s.api_key, s.steam_id);

    let state = app.state::<StatsState>();
    {
        let c = state.cache.lock().unwrap();
        if !force && c.key == cache_key {
            if let (Some(t), Some(d)) = (c.fetched, &c.data) {
                if t.elapsed() < CACHE_TTL {
                    return Ok(d.clone());
                }
            }
        }
    }

    let key = s.api_key.trim();
    let client = &state.client;

    let player = get(app, client, key, &format!("/players/steam/{}", s.steam_id.trim()))
        .await?
        .ok_or_else(|| t(app, "errors.noAccount"))?;
    let id = player["id"].as_i64().ok_or_else(|| t(app, "errors.invalidResponse"))?;

    // Spiel automatisch wählen: das mit den meisten Matches (bei Gleichstand CS:GO)
    let matches_in = |g: &str| player["ratings"][g]["matches"].as_i64().unwrap_or(0);
    let game = if matches_in("cs2") > matches_in("csgo") { "cs2" } else { "csgo" };

    let season = get(app, client, key, &format!("/players/{id}/seasons/current?game={game}")).await?;
    let matches = get(app, client, key, &format!("/players/{id}/matches?game={game}&limit=8"))
        .await?
        .unwrap_or(json!([]));

    let data = json!({
        "game": game,
        "player": player,
        "season": season,
        "matches": matches,
    });

    let mut c = state.cache.lock().unwrap();
    c.key = cache_key;
    c.fetched = Some(Instant::now());
    c.data = Some(data.clone());
    Ok(data)
}
