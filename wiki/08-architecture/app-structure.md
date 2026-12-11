---
id: app-structure
title: Struktura aplikacji (moduły, foldery)
category: architecture
status: stub
updated: 2026-12-11
depends_on: [architecture-overview]
related: [tech-stack-options, mod-sync, mc-launch-process]
sources: []
---

# Struktura aplikacji (moduły, foldery)

> **TL;DR:** Podział launchera na moduły i mapowanie na foldery w `app/`. Wypełniane w etapie 8 po wyborze technologii.

## Kontekst

Etap 8: „architektura plików, folderów i relacji oraz ustalenie brakujących rzeczy przed realizacją”.

## Szczegóły

### Moduły logiczne (niezależne od technologii)
| Moduł | Odpowiedzialność | Wiedza |
|-------|------------------|--------|
| `auth` | konta MS i offline, odświeżanie, magazyn tokenów | [mc-auth-microsoft](../02-minecraft/mc-auth-microsoft.md), [mc-auth-offline](../02-minecraft/mc-auth-offline.md) |
| `meta` | manifest wersji, version JSON, scalanie, reguły | [mc-version-manifest](../02-minecraft/mc-version-manifest.md) |
| `download` | kolejka pobierania, hashe, retry, cache | [mc-game-files](../02-minecraft/mc-game-files.md) |
| `java` | JRE: pobieranie, wykrywanie | [mc-java-runtime](../02-minecraft/mc-java-runtime.md) |
| `loaders` | instalatory Fabric/Quilt/NeoForge/Forge | [mod-loaders](../03-modding/mod-loaders.md) |
| `packs` | katalog, manifesty, walidacja | [modpack-manifest](../03-modding/modpack-manifest.md) |
| `sync` | planner + executor | [mod-sync](../04-launcher/mod-sync.md) |
| `instances` | stan i ustawienia instancji | [instance-settings](../04-launcher/instance-settings.md) |
| `launch` | budowanie komendy, proces gry, logi | [mc-launch-process](../02-minecraft/mc-launch-process.md) |
| `updater` | self-update | [self-update](../04-launcher/self-update.md) |
| `ui` | widoki i komponenty | [views](../07-product/views.md) |

### Foldery
_Po wyborze technologii ([tech-stack-options](../06-tech/tech-stack-options.md))._

## Wpływ na launcher

- Moduły bez zależności od UI → testowalne jednostkowo.

## Otwarte pytania

- [ ] Mapowanie modułów na foldery i warstwy (po ADR technologii).
- [ ] Format logów, telemetria/raporty błędów (czy w ogóle)?
- [x] Internacjonalizacja → **PL + EN** ([R-18](../01-project/requirements.md)); wszystkie teksty UI w plikach tłumaczeń od pierwszego commita (np. `src/lib/i18n/pl.json`, `en.json`).

## Powiązane

- [Architektura](architecture-overview.md) — kontekst.
- [Technologie](../06-tech/tech-stack-options.md) — determinuje strukturę folderów.
- [Synchronizacja](../04-launcher/mod-sync.md), [Uruchamianie](../02-minecraft/mc-launch-process.md) — kluczowe moduły.
