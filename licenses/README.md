# Licencje

**Blop Launcher, `blop-core`, `blopctl`, blop-hub:** MIT — [LICENSE](../LICENSE).

## Fonty (w launcherze i w grafikach `brand/`)

SIL Open Font License 1.1 — pełny tekst z prawami autorskimi:
[app/src/assets/licenses/fonts-OFL.txt](../app/src/assets/licenses/fonts-OFL.txt) (launcher pokazuje go w
Ustawienia → O launcherze → Licencje).

| Font | Autorzy | Pakiet |
|------|---------|--------|
| Inter | The Inter Project Authors | `@fontsource-variable/inter` 5.3.1 |
| Pixelify Sans | The Pixelify Sans Project Authors | `@fontsource-variable/pixelify-sans` 5.3.1 |
| JetBrains Mono | The JetBrains Mono Project Authors | `@fontsource-variable/jetbrains-mono` 5.3.1 |

## Główne biblioteki launchera

Licencje z metadanych pakietów (`cargo metadata`, `package.json`), stan 0.8.0. Pełne teksty są w pakietach źródłowych.

| Biblioteka | Licencja |
|------------|----------|
| Tauri 2 i wtyczki (dialog, updater, opener, notification, single-instance, deep-link), `@tauri-apps/api` | Apache-2.0 OR MIT |
| Svelte 5 | MIT |
| tokio | MIT |
| reqwest, serde, serde_json, keyring, sha1, sha2 | MIT OR Apache-2.0 |
| rustls | Apache-2.0 OR ISC OR MIT |
| zip | MIT |
| specta, tauri-specta | MIT |
| skinview3d 3.4.2, three.js (podgląd skina 3D, F-62; też w panelu www) | MIT |

## Pobierane w czasie działania (nie są częścią instalatora)

| Co | Licencja | Skąd |
|----|----------|------|
| authlib-injector 1.2.8 (agent Javy logujący grę przez konta Blop) | AGPL-3.0 | GitHub, wydanie projektu `yushijinhun/authlib-injector` |
| Minecraft, Java (Mojang, Adoptium), loadery, mody | licencje ich autorów | serwery Mojang, Adoptium, loaderów, Modrinth |

Logo „Kropla” i grafiki w `brand/` są częścią projektu (MIT); generuje je `tools/brand.py`.
