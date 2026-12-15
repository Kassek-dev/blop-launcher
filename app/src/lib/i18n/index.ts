// Own minimal i18n (R-18): PL + EN, keys shared by both files, `{var}` substitution. Decided in M5: no library.
import en from "./en.json";
import pl from "./pl.json";
import { detectLang, type Lang, langState } from "./state.svelte";

export { detectLang, type Lang };
export type Key = keyof typeof pl;

const dictionaries: Record<Lang, Record<Key, string>> = { pl, en };

/** `system` follows the OS/webview language. */
export function setLang(lang: Lang | "system") {
  langState.current = lang === "system" ? detectLang() : lang;
  document.documentElement.lang = langState.current;
}

export function t(key: Key, vars: Record<string, string | number> = {}, lang: Lang = langState.current): string {
  const text = dictionaries[lang][key] ?? dictionaries.pl[key] ?? key;
  return text.replace(/\{(\w+)\}/g, (m, name: string) => (name in vars ? String(vars[name]) : m));
}

export function lang(): Lang {
  return langState.current;
}

/** Localized text from the catalog/manifest (`en` falls back to `pl` on the server side). */
export function tx(text: { pl: string; en: string } | null | undefined): string {
  return text ? (langState.current === "en" ? text.en : text.pl) : "";
}

const units = ["B", "KB", "MB", "GB"];
/** 1 234 567 → "1,2 MB" (decimal units, locale separator). */
export function formatBytes(bytes: number): string {
  let v = bytes;
  let i = 0;
  while (v >= 1000 && i < units.length - 1) {
    v /= 1000;
    i++;
  }
  const n = new Intl.NumberFormat(langState.current, { maximumFractionDigits: v < 10 && i > 0 ? 1 : 0 }).format(v);
  return `${n} ${units[i]}`;
}

/** ISO date/time → "10 grudnia 2026" / "December 10, 2026". */
export function formatDate(iso: string): string {
  const d = new Date(iso);
  return Number.isNaN(d.getTime()) ? iso : d.toLocaleDateString(langState.current, { day: "numeric", month: "long", year: "numeric" });
}

/** Play time: 45 → "1 min", 8100 → "2 h 15 min" (the same units in both languages). */
export function formatDuration(seconds: number): string {
  const min = Math.max(1, Math.round(seconds / 60));
  const h = Math.floor(min / 60);
  if (!h) return `${min} min`;
  return min % 60 ? `${h} h ${min % 60} min` : `${h} h`;
}

/** "ostatnio grane wczoraj" style relative day. */
export function formatAgo(iso: string, now = new Date()): string {
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return iso;
  const day = (x: Date) => Date.UTC(x.getFullYear(), x.getMonth(), x.getDate()) / 86_400_000;
  const days = Math.round(day(now) - day(d));
  if (days <= 0) return t("time.today");
  if (days < 30) return new Intl.RelativeTimeFormat(langState.current, { numeric: "auto" }).format(-days, "day");
  return formatDate(iso);
}

/** Message for an AppError code from the core (app-structure: UI translates by `code`). */
export function errorMessage(code: string): string {
  const key = `error.${code}` as Key;
  return key in pl ? t(key) : t("error.unknown");
}
