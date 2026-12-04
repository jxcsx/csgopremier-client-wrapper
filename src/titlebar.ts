import { listen } from "@tauri-apps/api/event";
import { api, type AcStatus, type UpdateInfo } from "./api";
import { initI18n, t } from "./i18n";

const $ = <T extends HTMLElement = HTMLElement>(id: string) => document.getElementById(id) as T;

// ---------- Fenster-Buttons ----------
$("min").onclick = () => api.minimize();
$("max").onclick = () => api.toggleMaximize();
$("close").onclick = () => api.close();

let maximized = false;
function renderMaximized() {
  $("max-icon").toggleAttribute("hidden", maximized);
  $("restore-icon").toggleAttribute("hidden", !maximized);
  $("max").title = t(maximized ? "titlebar.restore" : "titlebar.maximize");
}
api.isMaximized().then((m) => {
  maximized = m;
  renderMaximized();
});
listen<boolean>("window-maximized", (e) => {
  maximized = e.payload;
  renderMaximized();
});

// ---------- Navigation der Website ----------
document.querySelectorAll<HTMLButtonElement>("[data-nav]").forEach((b) => {
  b.onclick = () => api.nav(b.dataset.nav as any);
});

// ---------- Panel ----------
$("panel").onclick = () => api.openPanel();

// ---------- Anti-Cheat-Status ----------
const acBtn = $<HTMLButtonElement>("ac");
const acText = $("ac-text");
let acStatus: AcStatus | null = null;
let acError = "";

function renderAc() {
  if (!acStatus) return;
  const s = acStatus.state;
  acBtn.dataset.state = s;
  acText.textContent = t(`ac.${s}`);
  acBtn.title = acError || [t(`ac.${s}Tip`), acStatus.path].filter(Boolean).join("\n");
}
function setAc(s: AcStatus) {
  acStatus = s;
  renderAc();
}

acBtn.onclick = async () => {
  const state = acBtn.dataset.state;
  if (state === "stopped") {
    acError = "";
    setAc({ state: "starting", path: acStatus?.path ?? "" });
    try {
      await api.acStart();
    } catch (e) {
      acError = String(e);
      setAc(await api.acStatus());
    }
  } else if (state === "missing") {
    api.openPanel("settings");
  }
};

api.acStatus().then(setAc);
listen<AcStatus>("ac-status", (e) => {
  acError = "";
  setAc(e.payload);
});

// ---------- Updates ----------
const updBtn = $<HTMLButtonElement>("update");
const updText = updBtn.querySelector("span")!;
let update: UpdateInfo | null = null;
let updPhase: "idle" | "loading" | "failed" = "idle";

function renderUpdate() {
  if (!update) return;
  updBtn.hidden = false;
  updText.textContent =
    updPhase === "loading"
      ? t("titlebar.updateLoading")
      : updPhase === "failed"
        ? t("titlebar.updateFailed")
        : t("titlebar.update", { version: update.version });
  if (updPhase !== "failed") {
    updBtn.title = update.notes
      ? t("titlebar.updateNotes", { version: update.version, notes: update.notes })
      : t("titlebar.updateTitle", { version: update.version });
  }
}
listen<UpdateInfo>("update-available", (e) => {
  update = e.payload;
  updPhase = "idle";
  renderUpdate();
});
updBtn.onclick = async () => {
  updBtn.disabled = true;
  updPhase = "loading";
  renderUpdate();
  try {
    await api.updateInstall();
  } catch (e) {
    updPhase = "failed";
    updBtn.title = String(e);
    updBtn.disabled = false;
    renderUpdate();
  }
};

// ---------- Tastenkürzel, wenn die Titelleiste fokussiert ist ----------
window.addEventListener("keydown", (e) => {
  if (e.key === "F5") api.nav("reload");
  if (e.altKey && e.key === "ArrowLeft") api.nav("back");
  if (e.altKey && e.key === "ArrowRight") api.nav("forward");
});
window.addEventListener("contextmenu", (e) => e.preventDefault());

// ---------- Sprache ----------
initI18n(() => {
  renderMaximized();
  renderAc();
  renderUpdate();
}).then(() => {
  renderMaximized();
  renderAc();
});
