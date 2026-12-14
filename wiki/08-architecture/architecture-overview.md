---
id: architecture-overview
title: Architektura — przegląd systemu
category: architecture
status: verified
updated: 2026-12-14
depends_on: [vision, modpack-manifest]
related: [vps-server, app-structure, self-update, tech-stack-options, mvp, data-flows, pack-builder, ci-release, implementation-readiness, blopctl, deployment, ADR-0006, ADR-0007, ADR-0008, ADR-0009, ADR-0011, ADR-0015, ADR-0017]
sources: [https://github.com/unmojang/drasl, https://github.com/yushijinhun/authlib-injector, https://docs.modrinth.com/api/, https://v2.tauri.app/plugin/updater/]
---

# Architektura — przegląd systemu

> **TL;DR:** Cztery części: **launcher** (Tauri + Svelte + Rust, u graczy), **serwer Blop** (Caddy + Drasl + **blop-hub** +
> publikowane paczki, zarządzany przez **`blopctl`**), **serwer gry** (instalowany też przez `blopctl`, z authlib-injector) i
> **GitHub** (kod, CI, wydania). Plus zewnętrzne: Mojang, Modrinth, Fabric/NeoForge/Forge Maven, Adoptium. Stan na 0.7.0.

## Kontekst

Mapa całego systemu. Decyzje etapu 8: [ADR-0006](../01-project/decisions/ADR-0006.md) (format i podpis),
[ADR-0007](../01-project/decisions/ADR-0007.md) (monorepo, serwer), [ADR-0008](../01-project/decisions/ADR-0008.md) (dystrybucja, Java, konta).
Późniejsze zmiany architektury: hub ([ADR-0009](../01-project/decisions/ADR-0009.md)), `blopctl` zamiast `prod.sh` i pack-buildera
w TS ([ADR-0011](../01-project/decisions/ADR-0011.md), [ADR-0012](../01-project/decisions/ADR-0012.md)), paczki lokalne
([ADR-0015](../01-project/decisions/ADR-0015.md)) i udostępnianie ich przez hub ([ADR-0016](../01-project/decisions/ADR-0016.md),
[ADR-0017](../01-project/decisions/ADR-0017.md)).

## Szczegóły

### Diagram kontekstu
```mermaid
flowchart LR
  subgraph PC[Komputer gracza]
    L[Blop Launcher]
    G[Gra Java + authlib-injector]
  end
  subgraph SRV[Serwer Blop: blopctl + Docker]
    CA[Caddy]
    PUB[(packs.: catalog.json + .sig, manifesty, assety, galerie)]
    D[Drasl auth.: konta, zaproszenia, skiny, peleryny]
    H[blop-hub hub.: znajomi, obecność, zaproszenia do gry, zgłoszenia, udostępnienia, propozycje]
    T[blopctl pack / announce]
  end
  S[Serwer gry MC + authlib-injector, blopctl game]
  GH[GitHub: repo, Actions, Releases, GHCR]
  MJ[Mojang: meta, biblioteki, assety, JRE]
  AD[Adoptium: JRE awaryjnie]
  MR[Modrinth API/CDN]
  LD[Fabric meta / NeoForge, Forge Maven]

  L -->|katalog, manifesty| CA --> PUB
  L -->|rejestracja, logowanie, skin| CA --> D
  L -->|token Drasla| CA --> H
  H -->|sprawdza token| D
  L -->|self-update latest.json| GH
  L --> MJ
  L --> AD
  L --> LD
  L -->|mody serwera i paczek lokalnych| MR
  L -->|uruchamia| G
  G -->|gra| S
  S -->|hasJoined| D
  S -->|stan serwera PUT /v1/game-servers| H
  T -->|generuje i podpisuje| PUB
  T -->|rozwiązuje wersje| MR
  T -->|proposals / import| H
```

### Odpowiedzialności
| Komponent | Odpowiada za | Strony wiki |
|-----------|--------------|-------------|
| Launcher | konta, instalacja, sync, paczki lokalne, znajomi, udostępnianie, ustawienia, uruchamianie, self-update | [app-structure](app-structure.md), [data-flows](data-flows.md) |
| Serwer Blop | publikacja paczek (podpisane), konta Drasl, hub; instalacja i obsługa przez `blopctl` | [vps-server](vps-server.md), [blopctl](blopctl.md), [pack-builder](pack-builder.md), [deployment](deployment.md) |
| blop-hub (Node/TS, SQLite) | znajomi, obecność, zaproszenia „Graj ze mną”, zgłoszenia awarii, stan serwerów gry, udostępnione paczki i propozycje | [ADR-0009](../01-project/decisions/ADR-0009.md), [ADR-0017](../01-project/decisions/ADR-0017.md) |
| Serwer gry | rozgrywka, weryfikacja sesji przez Drasl; `blopctl game` | [game-server](game-server.md) |
| GitHub | kod (monorepo), CI, wydania + `latest.json`, binarki `blopctl`, obraz `blop-hub` w GHCR | [ci-release](ci-release.md), [self-update](../04-launcher/self-update.md) |

Hosting (stan 2026-12): stack działa na publicznym VPS (aarch64) za systemowym Caddy właściciela (`BEHIND_PROXY`), tymczasowo —
pierwotne założenie ADR-0007 („VM na Proxmoxie w domu przez WireGuard”) pozostaje celem docelowym; szczegóły w [deployment](deployment.md).

### Kontrakty
| Kontrakt | Format | Gdzie |
|----------|--------|-------|
| Serwer Blop → launcher | `catalog.json` + `.sig` (z `authServer`, `hubServer`, ogłoszeniami), `manifest.json` | `schemas/` ([ADR-0006](../01-project/decisions/ADR-0006.md)) |
| Admin → `blopctl pack` | `pack.toml` + `pack.lock.json` | `schemas/pack-source.schema.json` |
| Launcher ↔ Drasl | API v3 (rejestracja, login, peleryna), Yggdrasil, Minecraft Services (skin) | [ADR-0008](../01-project/decisions/ADR-0008.md), [ADR-0014](../01-project/decisions/ADR-0014.md) |
| Launcher ↔ hub | HTTP `/v1/*`, `Authorization: Bearer <token Drasla>` | `server/hub/src/server.ts`, `blop-core::hub` |
| Paczka udostępniona | opis + zip `config/` | `schemas/shared-pack.schema.json` ([ADR-0017](../01-project/decisions/ADR-0017.md)) |
| Stan lokalny | `settings.json`, `instance.json`, `local-packs/<id>/pack.json` | `schemas/launcher-settings`, `instance`, `local-pack` |
| UI ↔ rdzeń | komendy i zdarzenia Tauri (typy z `tauri-specta`) | [app-structure](app-structure.md) |

## Wpływ na launcher

- Dla paczek serwera launcher jest „głupim” konsumentem manifestu: dobór wersji modów żyje w `blopctl pack`.
  Wyjątek: **paczki lokalne** — tam launcher sam rozwiązuje wersje i zależności przez Modrinth API (`blop-core::modrinth`).
- Ufa tylko podpisanemu katalogowi; wszystkie pliki weryfikowane hashem. Opis paczki od znajomego nie jest podpisany —
  launcher waliduje go (`share::check`) i pobiera tylko pliki z Modrinth po ich hashach.
- Adres katalogu i klucze w konfiguracji builda; adresy Drasla i huba w katalogu.
- CurseForge: kontrakt manifestu przewiduje źródło `curseforge`, ale `blopctl pack` jeszcze go nie obsługuje (brak klucza API) —
  w praktyce wszystkie mody pochodzą z Modrinth.
- Gotowość i niewiadome: [implementation-readiness](implementation-readiness.md).

## Otwarte pytania

- [x] Technologia launchera → Tauri 2 + Svelte 5 + Rust ([tech-stack-options](../06-tech/tech-stack-options.md), ADR-0002/0004).
- [x] ~~Narzędzie admina → CLI pack-builder w TypeScript/Node (ADR-0005)~~ — **nieaktualne**: od 0.5.0 `blopctl pack` w Rust
      ([ADR-0011](../01-project/decisions/ADR-0011.md), [pack-builder](pack-builder.md)); panel www (F-48) przed 1.0.0 (ADR-0018).
- [x] Monorepo → **tak** ([ADR-0007](../01-project/decisions/ADR-0007.md), 2026-12-11).
- [ ] Docelowe miejsce serwera Blop: zostaje publiczny VPS czy przeprowadzka na VM w domu (ADR-0007)?
- [ ] Obsługa CurseForge w `blopctl pack` (klucz API) — czy w ogóle potrzebna, skoro wszystko działa z Modrinth?

## Powiązane

- [Wizja](../01-project/vision.md), [Manifest paczki](../03-modding/modpack-manifest.md) — wejście.
- [Serwer VPS](vps-server.md), [blopctl](blopctl.md), [pack-builder](pack-builder.md), [Wdrożenie](deployment.md), [Struktura aplikacji](app-structure.md), [Przepływy](data-flows.md).
- [CI/CD](ci-release.md), [Gotowość do wdrożenia](implementation-readiness.md).
- [Self-update](../04-launcher/self-update.md), [Technologie](../06-tech/tech-stack-options.md), [MVP](../07-product/mvp.md).
- [ADR-0006](../01-project/decisions/ADR-0006.md), [ADR-0007](../01-project/decisions/ADR-0007.md), [ADR-0008](../01-project/decisions/ADR-0008.md),
  [ADR-0009](../01-project/decisions/ADR-0009.md), [ADR-0011](../01-project/decisions/ADR-0011.md), [ADR-0015](../01-project/decisions/ADR-0015.md),
  [ADR-0017](../01-project/decisions/ADR-0017.md).
