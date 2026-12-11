---
id: launcher-references
title: Istniejące launchery — referencje
category: launcher
status: draft
updated: 2026-12-11
depends_on: []
related: [tech-stack-options, design-references, features]
sources: [https://github.com/PrismLauncher/PrismLauncher, https://github.com/modrinth/code, https://github.com/HMCL-dev/HMCL, https://github.com/Voxelum/x-minecraft-launcher, https://github.com/ATLauncher/ATLauncher]
---

# Istniejące launchery — referencje

> **TL;DR:** Kilka dojrzałych, open-source'owych launcherów rozwiązało już problemy, które przed nami.
> Traktujemy je jako źródło wiedzy technicznej i inspiracji UX (z poszanowaniem licencji — bez kopiowania kodu GPL do niekompatybilnie licencjonowanego projektu).

## Kontekst

Pomaga w etapach 1 (wiedza), 3 (styl), 4 (technologia) i 5 (funkcje).

## Szczegóły

| Launcher | Technologia | Licencja ⚠️ do weryfikacji | Co warto podpatrzeć |
|----------|-------------|---------------------------|---------------------|
| Prism Launcher | C++ / Qt | GPL-3.0 | instalacja Forge/NeoForge, obsługa CF bez dystrybucji, instancje |
| Modrinth App (Theseus) | Rust + Tauri + Vue | GPL-3.0 | architektura Tauri, auth MS, mrpack, nowoczesny UI |
| HMCL | Java / JavaFX | GPL-3.0 | wsparcie authlib-injector, offline, wiele loaderów |
| X Minecraft Launcher (XMCL) | Electron + Vue | MIT | biblioteki JS do launchowania |
| ATLauncher | Java | GPL-3.0 | paczki zarządzane centralnie |
| GDLauncher | Rust/Tauri (nowsze wersje) ⚠️ | ⚠️ | UX, onboarding |

### Biblioteki, które mogą skrócić pracę ⚠️ do weryfikacji aktualności
- JS/TS: `@xmcl/core`, `@xmcl/installer`, `@xmcl/user` (MIT) — launch, instalacja loaderów, auth.
- Rust: crate'y z ekosystemu Modrinth (`theseus` — GPL), inne crate'y do launchowania.
- Java: biblioteki z HMCL (GPL).

## Wpływ na launcher

- Wybór technologii powinien uwzględnić dostępność sprawdzonych bibliotek ([tech-stack-options](../06-tech/tech-stack-options.md)).
- Ustalić licencję Blop Launchera przed wykorzystaniem kodu GPL.

## Otwarte pytania

- [x] Licencja → **MIT** (2026-12-11); nie kopiujemy kodu GPL (Prism, Modrinth App, HMCL) — tylko wzorce.
- [ ] Które launchery właściciel zna/lubi wizualnie? (wejście do [design-references](../05-design/design-references.md))

## Powiązane

- [Opcje technologii](../06-tech/tech-stack-options.md)
- [Referencje designu](../05-design/design-references.md)
- [Funkcjonalności](../07-product/features.md) — inspiracje funkcji.
