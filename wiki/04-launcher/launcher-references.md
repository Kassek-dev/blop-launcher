---
id: launcher-references
title: Istniejące launchery — referencje
category: launcher
status: verified
updated: 2026-12-14
depends_on: []
related: [tech-stack-options, design-references, features]
sources: [https://github.com/PrismLauncher/PrismLauncher, https://github.com/PrismLauncher/PrismLauncher/blob/develop/launcher/ui/dialogs/BlockedModsDialog.cpp, https://github.com/modrinth/code, https://github.com/modrinth/code/blob/main/packages/app-lib/COPYING.md, https://github.com/modrinth/code/blob/main/apps/app/Cargo.toml, https://github.com/HMCL-dev/HMCL, https://github.com/Voxelum/x-minecraft-launcher, https://github.com/Voxelum/minecraft-launcher-core-node, https://github.com/ATLauncher/ATLauncher, https://github.com/gorilla-devs/GDLauncher, https://github.com/gorilla-devs/GDLauncher-Carbon, https://flathub.org/apps/com.overwolf.curseforge]
---

# Istniejące launchery — referencje

> **TL;DR:** Kilka dojrzałych, open-source'owych launcherów rozwiązało już problemy, które przed nami.
> Traktujemy je jako źródło wiedzy technicznej i inspiracji UX (z poszanowaniem licencji — bez kopiowania kodu GPL
> do projektu na MIT). Najbliższy nam technologicznie jest Modrinth App (Rust + Tauri, GPL-3.0).

## Kontekst

Pomaga w etapach 1 (wiedza), 3 (styl), 4 (technologia) i 5 (funkcje).

## Szczegóły

Stan repozytoriów sprawdzony przez GitHub API 2026-12-14 (pole `license`, język, `archived`).

| Launcher | Technologia | Licencja | Co warto podpatrzeć |
|----------|-------------|----------|---------------------|
| Prism Launcher | C++ / Qt (fork MultiMC) | GPL-3.0 | instalacja Forge/NeoForge, instancje, obsługa modów CF zablokowanych dla API (okno „Blocked mods”) |
| Modrinth App (Theseus) | Rust (`theseus`, `theseus_gui`) + Tauri 2 + Vue 3; monorepo `modrinth/code` | backend aplikacji GPL-3.0-only (inne pakiety monorepo — własne licencje; branding Modrinth zastrzeżony) | architektura Tauri, auth MS, mrpack, nowoczesny UI |
| HMCL | Java / JavaFX | GPL-3.0 | konta: Microsoft, offline, Yggdrasil, **authlib-injector** (osobne pakiety w `HMCLCore/.../auth/`) |
| X Minecraft Launcher (XMCL) | Electron + Vue 3, TypeScript (monorepo) | MIT | biblioteki `@xmcl/*` (MIT) do launchowania |
| ATLauncher | Java | GPL-3.0 | paczki zarządzane centralnie (opis repo: „integrates multiple different ModPacks”; mechanizm dystrybucji ⚠️ do weryfikacji) |
| GDLauncher (stary) | JavaScript (Electron) | GPL-3.0, **zarchiwizowany** | — |
| GDLauncher Carbon (nowy) | Rust + Electron + SolidJS | **Business Source License 1.1** (po 4 latach od wydania → GPL-3.0) — kod niedostępny do ponownego użycia w produkcji | UX, onboarding |
| CurseForge App | aplikacja Overwolf; jest też wersja standalone (bez Overwolf), na Linux przez Flathub `com.overwolf.curseforge` | **własnościowa** (Overwolf) | katalog CF, profile z loaderami |

### Szczegóły warte uwagi
- **Prism — zablokowane mody CurseForge**: gdy autor moda zabronił dystrybucji przez API, Prism pokazuje
  `BlockedModsDialog` — linki do pobrania w przeglądarce, obserwuje katalog (np. Pobrane) przez
  `QFileSystemWatcher` i rozpoznaje pobrane pliki po hashu. Wzorzec dla naszej obsługi CF bez dystrybucji
  (zob. [mod-sync](mod-sync.md)).
- **Modrinth App** — backend `theseus` (crate Rust) z opcjonalną funkcją `tauri`; frontend Vue 3 + `@tauri-apps/api` 2.
- **GDLauncher Carbon** — tylko inspiracja wizualna; licencja BSL wyklucza użycie kodu.
- **CurseForge App** — technologia wersji standalone (Electron?) nie potwierdzona w źródle pierwotnym. ⚠️ do weryfikacji

### Biblioteki, które mogą skrócić pracę
- JS/TS: `@xmcl/core`, `@xmcl/installer`, `@xmcl/user` (MIT). Repo `Voxelum/minecraft-launcher-core-node`
  jest **zarchiwizowane**; pakiety rozwijane są dalej w monorepo XMCL (`packages/core`, `installer`, `user`, …).
  Dla nas bez znaczenia — rdzeń w Rust ([ADR-0002](../01-project/decisions/ADR-0002.md)).
- Rust: `theseus` z Modrinth App (GPL-3.0 — nie do wykorzystania w projekcie MIT, tylko do czytania wzorców).
- Java: biblioteki z HMCL (GPL).

## Wpływ na launcher

- Licencja Blop Launchera to MIT — kod Prism, Modrinth App, HMCL, ATLauncher (GPL) i GDLauncher Carbon (BSL)
  służy tylko jako dokumentacja zachowań, nie jako źródło kodu.
- Obsługa modów CF bez zgody na dystrybucję: wzorzec Prism (ręczne pobranie + rozpoznanie pliku po hashu) jest
  sprawdzoną alternatywą dla hostowania pliku na VPS.

## Otwarte pytania

- [x] Licencja → **MIT** (2026-12-11); nie kopiujemy kodu GPL (Prism, Modrinth App, HMCL) — tylko wzorce.
- [ ] Które launchery właściciel zna/lubi wizualnie? (wejście do [design-references](../05-design/design-references.md))

## Powiązane

- [Opcje technologii](../06-tech/tech-stack-options.md)
- [Referencje designu](../05-design/design-references.md)
- [Funkcjonalności](../07-product/features.md) — inspiracje funkcji.
