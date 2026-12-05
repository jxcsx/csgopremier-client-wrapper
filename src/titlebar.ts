import { listen } from "@tauri-apps/api/event";
import { api, type AcStatus, type UpdateInfo, type VolumeState } from "./api";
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
// an update found before this page loaded
api.updatePending().then((u) => {
  if (u && !update) {
    update = u;
    renderUpdate();
  }
});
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

// ---------- Volume of the website sounds ----------
const volBox = $("vol");
const volSlider = $<HTMLInputElement>("vol-slider");
const volBtn = $("vol-btn");
let vol: VolumeState = { volume: 100, muted: false };

function renderVol() {
  volSlider.value = String(vol.volume);
  volBox.dataset.level = vol.muted || vol.volume === 0 ? "muted" : vol.volume < 50 ? "low" : "high";
  volBtn.title = `${t(vol.muted ? "titlebar.unmute" : "titlebar.mute")} - ${t("titlebar.volume", { n: vol.volume })}`;
}
// send at most once per frame while dragging
let volQueued = false;
function sendVol() {
  renderVol();
  if (volQueued) return;
  volQueued = true;
  requestAnimationFrame(() => {
    volQueued = false;
    api.setVolume(vol.volume, vol.muted);
  });
}
volSlider.addEventListener("input", () => {
  vol = { volume: Number(volSlider.value), muted: false };
  sendVol();
});
volSlider.addEventListener("pointerdown", () => volBox.classList.add("dragging"));
window.addEventListener("pointerup", () => volBox.classList.remove("dragging"));
volBtn.onclick = () => {
  // unmuting at 0 % jumps back to 50 %
  vol = vol.muted || vol.volume === 0 ? { volume: vol.volume || 50, muted: false } : { ...vol, muted: true };
  sendVol();
};
volBox.addEventListener(
  "wheel",
  (e) => {
    e.preventDefault();
    const step = e.deltaY < 0 ? 5 : -5;
    vol = { volume: Math.max(0, Math.min(100, vol.volume + step)), muted: false };
    sendVol();
  },
  { passive: false },
);
api.getVolume().then((v) => {
  vol = v;
  renderVol();
});
listen<VolumeState>("volume-changed", (e) => {
  vol = e.payload;
  renderVol();
});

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
  renderVol();
}).then(() => {
  renderMaximized();
  renderAc();
  renderVol();
});
