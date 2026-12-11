// Current UI language as reactive state: templates calling t() re-render when it changes.
export type Lang = "pl" | "en";

export function detectLang(navigatorLanguage = globalThis.navigator?.language ?? "pl"): Lang {
  return navigatorLanguage.toLowerCase().startsWith("pl") ? "pl" : "en";
}

export const langState = $state<{ current: Lang }>({ current: detectLang() });
