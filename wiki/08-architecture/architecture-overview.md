---
id: architecture-overview
title: Architektura — przegląd systemu
category: architecture
status: draft
updated: 2026-12-11
depends_on: [vision, modpack-manifest]
related: [vps-server, app-structure, self-update, tech-stack-options, mvp, data-flows, pack-builder, ci-release, implementation-readiness, ADR-0006, ADR-0007, ADR-0008]
sources: []
---

# Architektura — przegląd systemu

> **TL;DR:** Cztery części: **launcher** (Tauri + Svelte + Rust, u graczy), **serwer Blop** (Proxmox w domu: Caddy + Drasl + publikowane paczki,
> pack-builder), **serwer gry** (osobno, z authlib-injector) i **GitHub** (kod, CI, wydania). Plus CDN-y: Mojang, Modrinth, CurseForge, Adoptium.

## Kontekst

Mapa całego systemu. Decyzje etapu 8: [ADR-0006](../01-project/decisions/ADR-0006.md) (format i podpis),
[ADR-0007](../01-project/decisions/ADR-0007.md) (monorepo, serwer), [ADR-0008](../01-project/decisions/ADR-0008.md) (dystrybucja, Java, konta).

## Szczegóły

### Diagram kontekstu
```mermaid
flowchart LR
  subgraph PC[Komputer gracza]
    L[Blop Launcher]
    G[Gra Java + authlib-injector]
  end
  subgraph HOME[Serwer Blop: VM na Proxmoxie, przez WireGuard]
    CA[Caddy TLS]
    PUB[(packs.: catalog.json + .sig, manifesty, pliki)]
    D[Drasl auth.: konta, zaproszenia, skiny]
    T[pack-builder CLI]
  end
  S[Serwer gry MC + authlib-injector]
  GH[GitHub: repo, Actions, Releases]
  MJ[Mojang: meta, biblioteki, assety, JRE]
  AD[Adoptium: JRE awaryjnie]
  MR[Modrinth CDN/API]
  CF[CurseForge CDN/API]

  L -->|katalog, manifesty| CA --> PUB
  L -->|rejestracja, logowanie| CA --> D
  L -->|self-update| GH
  L --> MJ
  L --> AD
  L -->|pliki modów| MR
  L -->|pliki modów| CF
  L -->|uruchamia| G
  G -->|gra| S
  S -->|hasJoined| D
  T -->|generuje i podpisuje| PUB
  T -->|API z kluczem| CF
  T --> MR
```

### Odpowiedzialności
| Komponent | Odpowiada za | Strony wiki |
|-----------|--------------|-------------|
| Launcher | konta, instalacja, sync, ustawienia, uruchamianie, self-update | [app-structure](app-structure.md), [data-flows](data-flows.md) |
| Serwer Blop | publikacja paczek (podpisane), konta Drasl, klucz CF | [vps-server](vps-server.md), [pack-builder](pack-builder.md) |
| Serwer gry | rozgrywka, weryfikacja sesji przez Drasl | [vps-server](vps-server.md) |
| GitHub | kod (monorepo), CI, wydania + `latest.json` | [ci-release](ci-release.md), [self-update](../04-launcher/self-update.md) |

### Kontrakty
| Kontrakt | Format | Gdzie |
|----------|--------|-------|
| Serwer Blop → launcher | `catalog.json` + `.sig`, `manifest.json` | `schemas/` ([ADR-0006](../01-project/decisions/ADR-0006.md)) |
| Admin → pack-builder | `pack.toml` + `pack.lock.json` | `schemas/pack-source.schema.json` |
| Launcher ↔ Drasl | API v3 (rejestracja, login), Yggdrasil | [ADR-0008](../01-project/decisions/ADR-0008.md) |
| Stan lokalny | `settings.json`, `instance.json` | `schemas/` |
| UI ↔ rdzeń | komendy i zdarzenia Tauri (typy z `tauri-specta`) | [app-structure](app-structure.md) |

## Wpływ na launcher

- Launcher jest „głupim” konsumentem manifestu: logika doboru wersji modów żyje w pack-builderze.
- Ufa tylko podpisanemu katalogowi; wszystkie pliki weryfikowane hashem.
- Adres katalogu w konfiguracji builda; adres Drasla w katalogu.
- Gotowość i niewiadome: [implementation-readiness](implementation-readiness.md).

## Otwarte pytania

- [x] Technologia launchera → Tauri 2 + Svelte 5 + Rust ([tech-stack-options](../06-tech/tech-stack-options.md), ADR-0002/0004).
- [x] Narzędzie admina → CLI pack-builder w TypeScript/Node (ADR-0005); panel www po MVP.
- [x] Monorepo → **tak** ([ADR-0007](../01-project/decisions/ADR-0007.md), 2026-12-11).

## Powiązane

- [Wizja](../01-project/vision.md), [Manifest paczki](../03-modding/modpack-manifest.md) — wejście.
- [Serwer VPS](vps-server.md), [pack-builder](pack-builder.md), [Struktura aplikacji](app-structure.md), [Przepływy](data-flows.md).
- [CI/CD](ci-release.md), [Gotowość do wdrożenia](implementation-readiness.md).
- [Self-update](../04-launcher/self-update.md), [Technologie](../06-tech/tech-stack-options.md), [MVP](../07-product/mvp.md).
- [ADR-0006](../01-project/decisions/ADR-0006.md), [ADR-0007](../01-project/decisions/ADR-0007.md), [ADR-0008](../01-project/decisions/ADR-0008.md).
