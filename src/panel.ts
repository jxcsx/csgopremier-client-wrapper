import { listen } from "@tauri-apps/api/event";
import { getVersion } from "@tauri-apps/api/app";
import { openUrl } from "@tauri-apps/plugin-opener";
import { api, type Settings } from "./api";
import { initI18n, intlLocale, t } from "./i18n";

const $ = <T extends HTMLElement = HTMLElement>(id: string) => document.getElementById(id) as T;
const esc = (s: unknown) => String(s ?? "").replace(/[&<>"']/g, (c) => `&#${c.charCodeAt(0)};`);
const pct = (n: number | null | undefined) => (n == null ? "–" : `${Math.round(n * 100)}%`);
const num = (n: number | null | undefined, d = 0) =>
  n == null ? "–" : n.toLocaleString(intlLocale(), { minimumFractionDigits: d, maximumFractionDigits: d });

$("close").onclick = () => api.close();
window.addEventListener("keydown", (e) => {
  if (e.key === "Escape" && document.activeElement?.id !== "hotkey") api.close();
});

// Externe Links im Standardbrowser
document.addEventListener("click", (e) => {
  const a = (e.target as HTMLElement).closest("a[data-ext]") as HTMLAnchorElement | null;
  if (a) {
    e.preventDefault();
    openUrl(a.href);
  }
});

// ---------- Tabs ----------
let statsLoaded = false;
function showTab(name: string) {
  document.querySelectorAll<HTMLButtonElement>(".tabs button").forEach((b) =>
    b.classList.toggle("active", b.dataset.tab === name),
  );
  document.querySelectorAll(".tab").forEach((el) => el.classList.toggle("active", el.id === `tab-${name}`));
  if (name === "stats" && !statsLoaded) loadStats(false);
}
document.querySelectorAll<HTMLButtonElement>(".tabs button").forEach((b) => {
  b.onclick = () => showTab(b.dataset.tab!);
});
listen<string>("panel-tab", (e) => showTab(e.payload));

// ---------- Statistiken ----------
const statsBody = $("stats-body");
// Letzter Zustand, damit bei Sprachwechsel neu gerendert werden kann
let statsData: any = null;
let statsError: string | null = null;

async function loadStats(force: boolean) {
  statsLoaded = true;
  if (!statsBody.querySelector(".card")) statsBody.innerHTML = `<div class="empty">${t("stats.loading")}</div>`;
  try {
    statsData = await api.stats(force);
    statsError = null;
  } catch (e) {
    statsData = null;
    statsError = String(e);
  }
  renderStats();
}

function renderStats() {
  if (statsError !== null) return renderStatsError(statsError);
  if (!statsData) return;
  const d = statsData;
  const p = d.player;
  const game: "csgo" | "cs2" = d.game;
  const r = p.ratings?.[game] ?? {};
  const s = d.season;
  const st = s?.stats;
  const sg = s?.skillGroup ?? r.skillGroup;
  const rating = s?.rating ?? r.rating;
  const placed = s?.placed ?? r.placed;
  const rank = s?.rank ?? r.rank;

  const ratingHtml = placed
    ? `${sg?.imageUrl ? `<img class="rank-img" src="${esc(sg.imageUrl)}" alt="">` : ""}
       <div class="num">${esc(rating)}</div>
       <div class="muted small">${esc(sg?.name ?? "")}${rank ? ` · #${esc(rank)}` : ""}</div>`
    : `<div class="num">–</div><div class="muted small">${esc(t("stats.placement", { n: r.placementWinsRemaining ?? "?" }))}</div>`;

  const stat = (v: string, label: string) =>
    `<div class="stat"><div class="v">${v}</div><div class="l">${esc(t(label))}</div></div>`;
  const statsGrid = [
    stat(`${esc(s?.wins ?? r.wins ?? 0)}/${esc(s?.matches ?? r.matches ?? 0)}`, "stats.winsMatches"),
    stat(pct(s?.winRate ?? r.winRate), "stats.winrate"),
    ...(st
      ? [
          stat(num(st.kdRatio, 2), "stats.kd"),
          stat(num(st.adr, 1), "stats.adr"),
          stat(pct(st.headshotRate), "stats.headshots"),
          stat(num(st.avgKills, 1), "stats.killsPerMatch"),
        ]
      : [stat("–", game === "cs2" ? "stats.kdCsgoOnly" : "stats.kd")]),
  ].join("");

  const maps = [...(s?.maps ?? [])]
    .sort((a: any, b: any) => b.wins + b.losses - (a.wins + a.losses))
    .slice(0, 5)
    .map(
      (m: any) => `<div class="item">
        <span class="map">${esc(m.map?.name)}</span>
        <span class="muted small">${m.wins}W ${m.losses}L</span>
        <span class="bar-wr"><i style="width:${Math.round((m.winRate ?? 0) * 100)}%"></i></span>
        <span class="delta">${pct(m.winRate)}</span></div>`,
    )
    .join("");

  const matches = (d.matches ?? [])
    .map((m: any) => {
      const delta = m.ratingChange;
      const when = new Date(m.playedAt).toLocaleString(intlLocale(), {
        day: "2-digit",
        month: "2-digit",
        hour: "2-digit",
        minute: "2-digit",
      });
      return `<div class="item ${m.result === "win" ? "win" : m.result === "loss" ? "loss" : ""}">
        <span class="map">${esc(m.map?.name)}<br><span class="muted small">${esc(when)}</span></span>
        <span class="score">${m.score?.team ?? "?"} : ${m.score?.opponent ?? "?"}</span>
        <span class="delta ${delta > 0 ? "pos" : delta < 0 ? "neg" : "muted"}">${delta == null || m.ratingInvalidated ? "–" : (delta > 0 ? "+" : "") + delta}</span>
      </div>`;
    })
    .join("");

  statsBody.innerHTML = `
    <div class="card">
      <div class="profile">
        <img class="avatar" src="${esc(p.avatarUrl)}" alt="">
        <div>
          <div class="name">${esc(p.username)}
            ${p.premiumTier && p.premiumTier !== "none" ? `<span class="badge">${esc(p.premiumTier)}</span>` : ""}
            ${p.banned ? `<span class="badge bad">${esc(t("stats.banned"))}</span>` : ""}
          </div>
          <div class="muted small">${esc(s?.season?.name ?? t("stats.noSeason"))} · ${game === "cs2" ? "CS2" : "CS:GO"}</div>
          <a class="small" href="${esc(p.profileUrl)}" data-ext>${esc(t("stats.openProfile"))}</a>
        </div>
        <div class="rating">${ratingHtml}</div>
      </div>
    </div>

    <div class="card"><h3>${esc(t("stats.season"))}</h3><div class="grid">${statsGrid}</div></div>
    ${maps ? `<div class="card"><h3>${esc(t("stats.maps"))}</h3><div class="list">${maps}</div></div>` : ""}
    <div class="card"><h3><span>${esc(t("stats.recentMatches"))}</span><button class="btn ghost small" id="refresh">${esc(t("stats.refresh"))}</button></h3>
      <div class="list">${matches || `<div class="muted">${esc(t("stats.noMatches"))}</div>`}</div>
    </div>
    <!-- Attributionstext ist von csgopremier vorgegeben und bleibt englisch -->
    <div class="attribution">Data from <a href="https://csgopremier.com/" data-ext>csgopremier.com</a></div>`;

  $("refresh").onclick = () => loadStats(true);
}

function renderStatsError(msg: string) {
  if (msg === "not_configured") {
    const settingsLink = `<a href="#" id="goto-settings">${esc(t("stats.settingsLink"))}</a>`;
    const devLink = `<a href="https://csgopremier.com/developers/docs" data-ext>${esc(t("stats.devPage"))}</a>`;
    statsBody.innerHTML = `<div class="empty">${esc(t("stats.notConfigured"))}<br>
      ${esc(t("stats.notConfiguredHint")).replace("{settings}", settingsLink)}<br><br>
      <span class="small">${esc(t("stats.apiKeyHint")).replace("{link}", devLink)}</span></div>`;
    $("goto-settings").addEventListener("click", (ev) => {
      ev.preventDefault();
      showTab("settings");
    });
  } else {
    statsBody.innerHTML = `<div class="empty"><span class="err">${esc(msg)}</span><br><br>
      <button class="btn ghost" id="retry">${esc(t("stats.retry"))}</button></div>`;
    $("retry").addEventListener("click", () => loadStats(true));
  }
}

// ---------- Einstellungen ----------
const form = $<HTMLFormElement>("settings-form");
const saveMsg = $("save-msg");
let current: Settings;

function fillForm(s: Settings) {
  for (const [k, v] of Object.entries(s)) {
    const el = form.elements.namedItem(k) as HTMLInputElement | HTMLSelectElement | null;
    if (!el) continue;
    if (el instanceof HTMLInputElement && el.type === "checkbox") el.checked = Boolean(v);
    else el.value = String(v ?? "");
  }
}

function readForm(): Settings {
  const out: any = { ...current };
  for (const k of Object.keys(current)) {
    const el = form.elements.namedItem(k) as HTMLInputElement | HTMLSelectElement | null;
    if (!el) continue;
    out[k] = el instanceof HTMLInputElement && el.type === "checkbox" ? el.checked : el.value.trim();
  }
  return out;
}

api.getSettings().then((s) => {
  current = s;
  fillForm(s);
});
api.acDefaultPath().then((p) => ($<HTMLInputElement>("ac-path").placeholder = p));

form.onsubmit = async (e) => {
  e.preventDefault();
  const next = readForm();
  saveMsg.className = "muted";
  saveMsg.textContent = t("settings.saving");
  try {
    await api.saveSettings(next);
    current = next;
    saveMsg.className = "ok";
    saveMsg.textContent = t("settings.saved");
    statsLoaded = false; // neue Stats-Einstellungen → neu laden beim nächsten Öffnen
  } catch (err) {
    saveMsg.className = "err";
    saveMsg.textContent = String(err);
  }
  setTimeout(() => saveMsg.className === "ok" && (saveMsg.textContent = ""), 2500);
};

// Hotkey-Recorder
const hk = $<HTMLInputElement>("hotkey");
let recording = false;
hk.addEventListener("focus", () => {
  recording = true;
  hk.classList.add("recording");
  hk.dataset.prev = hk.value;
  hk.value = t("settings.hotkeyRecording");
});
hk.addEventListener("blur", () => {
  hk.classList.remove("recording");
  if (recording) hk.value = hk.dataset.prev ?? "";
  recording = false;
});
hk.addEventListener("keydown", (e) => {
  e.preventDefault();
  if (e.key === "Escape") return hk.blur();
  if (e.key === "Backspace" || e.key === "Delete") {
    recording = false;
    hk.value = "";
    return hk.blur();
  }
  if (["Control", "Shift", "Alt", "Meta"].includes(e.key)) return;
  const parts: string[] = [];
  if (e.ctrlKey || e.metaKey) parts.push("CommandOrControl");
  if (e.altKey) parts.push("Alt");
  if (e.shiftKey) parts.push("Shift");
  parts.push(e.code);
  recording = false;
  hk.value = parts.join("+");
  hk.blur();
});

// Updates
const updState = $("update-state");
const updBtn = $<HTMLButtonElement>("update-check");
// Letzte Meldung als Schlüssel merken, damit sie bei Sprachwechsel mitwechselt
let updMsg: { cls: string; key?: string; vars?: Record<string, string>; raw?: string } | null = null;
function renderUpdState() {
  if (!updMsg) return;
  updState.className = updMsg.cls;
  updState.textContent = updMsg.raw ?? t(updMsg.key!, updMsg.vars);
}
api.updateEnabled().then((on) => {
  if (!on) {
    updMsg = { cls: "muted", key: "settings.updDisabled" };
    updBtn.disabled = true;
    renderUpdState();
  }
});
updBtn.onclick = async () => {
  updBtn.disabled = true;
  updMsg = { cls: "muted", key: "settings.updSearching" };
  renderUpdState();
  try {
    const u = await api.updateCheck();
    updMsg = u
      ? { cls: "ok", key: "settings.updAvailable", vars: { version: u.version } }
      : { cls: "muted", key: "settings.updLatest" };
  } catch (e) {
    updMsg = { cls: "err", raw: String(e) };
  }
  renderUpdState();
  updBtn.disabled = false;
};

// ---------- Info ----------
getVersion().then((v) => ($("version").textContent = v));

// ---------- Start ----------
// Erst Sprache laden, dann den Start-Tab öffnen (alles oben ist dann initialisiert)
initI18n(() => {
  renderStats();
  renderUpdState();
  if (saveMsg.className !== "err") saveMsg.textContent = "";
  if (recording) hk.value = t("settings.hotkeyRecording");
}).then(() => {
  showTab(new URLSearchParams(location.search).get("tab") ?? "stats");
});
