import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import en from "../locales/en.json";
import de from "../locales/de.json";

type Dict = Record<string, unknown>;
const DICTS: Record<string, Dict> = { en, de };
const FALLBACK = "en";

let lang = FALLBACK;

export const getLang = () => lang;
/** BCP-47-Tag für Intl (Datum, Zahlen) */
export const intlLocale = () => (lang === "de" ? "de-DE" : "en-US");

function lookup(dict: Dict, key: string): string | undefined {
  const v = key.split(".").reduce<unknown>((acc, k) => (acc as Dict | undefined)?.[k], dict);
  return typeof v === "string" ? v : undefined;
}

/** t("stats.placement", { n: 3 }) */
export function t(key: string, vars?: Record<string, string | number>): string {
  let s = lookup(DICTS[lang] ?? {}, key) ?? lookup(DICTS[FALLBACK], key) ?? key;
  if (vars) for (const [k, v] of Object.entries(vars)) s = s.split(`{${k}}`).join(String(v));
  return s;
}

/**
 * Statische Texte im HTML übersetzen:
 *   data-i18n="key"             → textContent
 *   data-i18n-title="key"       → title
 *   data-i18n-placeholder="key" → placeholder
 */
export function applyDom(root: ParentNode = document) {
  document.documentElement.lang = lang;
  root.querySelectorAll<HTMLElement>("[data-i18n]").forEach((el) => (el.textContent = t(el.dataset.i18n!)));
  root.querySelectorAll<HTMLElement>("[data-i18n-title]").forEach((el) => (el.title = t(el.dataset.i18nTitle!)));
  root
    .querySelectorAll<HTMLInputElement>("[data-i18n-placeholder]")
    .forEach((el) => (el.placeholder = t(el.dataset.i18nPlaceholder!)));
}

/** Sprache vom Backend holen, DOM übersetzen und bei Sprachwechsel live aktualisieren. */
export async function initI18n(onChange?: () => void) {
  try {
    lang = await invoke<string>("get_locale");
  } catch {
    lang = FALLBACK;
  }
  applyDom();
  listen<string>("locale-changed", (e) => {
    lang = e.payload;
    applyDom();
    onChange?.();
  });
}
