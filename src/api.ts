import { invoke } from "@tauri-apps/api/core";

export type AcState = "running" | "stopped" | "starting" | "missing";
export interface AcStatus {
  state: AcState;
  path: string;
}

export interface Settings {
  language: "system" | "en" | "de";
  volume: number;
  muted: boolean;
  acNotifyOnStop: boolean;
  acPath: string;
  closeToTray: boolean;
  startMinimized: boolean;
  hotkeyEnabled: boolean;
  hotkey: string;
  apiKey: string;
  steamId: string;
  autoUpdate: boolean;
}

export interface VolumeState {
  volume: number;
  muted: boolean;
}

export interface UpdateInfo {
  version: string;
  notes?: string | null;
}

export const api = {
  minimize: () => invoke("win_minimize"),
  toggleMaximize: () => invoke("win_toggle_maximize"),
  isMaximized: () => invoke<boolean>("win_is_maximized"),
  close: () => invoke("win_close"),
  nav: (action: "back" | "forward" | "reload" | "home") => invoke("site_nav", { action }),
  openPanel: (tab?: string) => invoke("open_panel", { tab }),

  acStatus: () => invoke<AcStatus>("ac_status"),
  acStart: () => invoke("ac_start"),
  acDefaultPath: () => invoke<string>("ac_default_path"),

  getSettings: () => invoke<Settings>("get_settings"),
  saveSettings: (newSettings: Settings) => invoke("save_settings", { newSettings }),

  stats: (force = false) => invoke<any>("stats_overview", { force }),

  updateEnabled: () => invoke<boolean>("update_enabled"),
  updateCheck: () => invoke<UpdateInfo | null>("update_check"),
  updateInstall: () => invoke("update_install"),
  updatePending: () => invoke<UpdateInfo | null>("update_pending"),

  getVolume: () => invoke<VolumeState>("get_volume"),
  setVolume: (volume: number, muted: boolean) => invoke("set_volume", { volume, muted }),
  openLogDir: () => invoke("open_log_dir"),
};
