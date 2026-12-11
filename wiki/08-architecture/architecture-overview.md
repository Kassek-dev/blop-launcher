---
id: architecture-overview
title: Architektura — przegląd systemu
category: architecture
status: draft
updated: 2026-12-11
depends_on: [vision, modpack-manifest]
related: [vps-server, app-structure, self-update, tech-stack-options, mvp]
sources: []
---

# Architektura — przegląd systemu

> **TL;DR:** Trzy części: **launcher** (desktop, u graczy), **VPS** (katalog i manifesty paczek, opcjonalnie pliki,
> narzędzie admina, ewentualnie Yggdrasil) i **GitHub Releases** (wydania launchera). Plus zewnętrzne: Mojang, Microsoft/Xbox, Modrinth, CurseForge CDN.

## Kontekst

Etap 8 doprecyzuje szczegóły; ta strona daje mapę od początku, żeby wszystkie strony wiki wiedziały, gdzie „pasują”.

## Szczegóły

### Diagram kontekstu
```mermaid
flowchart LR
  subgraph PC[Komputer gracza]
    L[Blop Launcher]
    G[Proces gry Java]
  end
  subgraph VPS[VPS właściciela]
    C[catalog.json + manifesty]
    F[pliki direct / overrides]
    T[narzędzie admina: pack builder]
    Y[(opcjonalnie: Yggdrasil / Drasl)]
    S[(serwer gry MC)]
  end
  GH[GitHub Releases]
  MJ[Mojang: meta, biblioteki, assety, JRE]
  MS[Microsoft / Xbox / MC Services]
  MR[Modrinth CDN/API]
  CF[CurseForge CDN]

  L -->|katalog, manifesty| C
  L --> F
  L -->|self-update| GH
  L --> MJ
  L -->|logowanie| MS
  L --> MR
  L --> CF
  L -->|uruchamia| G
  G --> S
  T -->|generuje| C
  T -->|API z kluczem| CF
  T --> MR
```

### Odpowiedzialności
| Komponent | Odpowiada za | Strony wiki |
|-----------|--------------|-------------|
| Launcher | konta, instalacja, sync, ustawienia, uruchamianie, self-update | [app-structure](app-structure.md) |
| VPS | publikacja paczek, klucz CF, pliki prywatne | [vps-server](vps-server.md) |
| GitHub | kod, CI, wydania + metadane aktualizacji | [self-update](../04-launcher/self-update.md) |

## Wpływ na launcher

- Launcher jest „głupim” konsumentem manifestu: logika doboru wersji modów żyje w narzędziu admina.
- Wszystkie zewnętrzne URL-e konfigurowalne (adres VPS w konfiguracji builda).

## Otwarte pytania

- [x] Technologia launchera → Tauri 2 + Svelte 5 + Rust ([tech-stack-options](../06-tech/tech-stack-options.md), ADR-0002/0004).
- [x] Narzędzie admina → CLI pack-builder w TypeScript/Node (ADR-0005); panel www po MVP.
- [ ] Monorepo (`app/` + `server/` + `tools/`) czy osobne repozytoria?

## Powiązane

- [Wizja](../01-project/vision.md), [Manifest paczki](../03-modding/modpack-manifest.md) — wejście.
- [Serwer VPS](vps-server.md), [Struktura aplikacji](app-structure.md) — szczegóły komponentów.
- [Self-update](../04-launcher/self-update.md), [Technologie](../06-tech/tech-stack-options.md), [MVP](../07-product/mvp.md).
