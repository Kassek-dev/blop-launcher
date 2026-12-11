// Minimal i18n (R-18): PL + EN, keys shared by both files. Library choice (svelte-i18n vs own) is decided in M5.
import en from "./en.json";
import pl from "./pl.json";

export type Lang = "pl" | "en";
export type Key = keyof typeof pl;

const dictionaries: Record<Lang, Record<Key, string>> = { pl, en };

export function detectLang(navigatorLanguage = globalThis.navigator?.language ?? "pl"): Lang {
  return navigatorLanguage.toLowerCase().startsWith("pl") ? "pl" : "en";
}

let current: Lang = detectLang();

export function setLang(lang: Lang) {
  current = lang;
}

export function t(key: Key, vars: Record<string, string | number> = {}, lang: Lang = current): string {
  const text = dictionaries[lang][key] ?? dictionaries.pl[key] ?? key;
  return text.replace(/\{(\w+)\}/g, (m, name: string) => (name in vars ? String(vars[name]) : m));
}

export function lang(): Lang {
  return current;
}

/** Message for an AppError code from the core (app-structure: UI translates by `code`). */
export function errorMessage(code: string): string {
  const key = `error.${code}` as Key;
  return key in pl ? t(key) : t("error.unknown");
}
