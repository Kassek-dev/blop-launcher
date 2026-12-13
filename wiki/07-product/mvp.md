---
id: mvp
title: Zakres MVP
category: product
status: draft
updated: 2026-12-13
depends_on: [features]
related: [ADR-0005, requirements, architecture-overview, vps-server]
sources: []
---

# Zakres MVP

> **TL;DR:** Blop Launcher 0.x (beta) na **Windows + Linux**, loadery **Fabric + NeoForge**, konta Blop (Drasl)
> z kodami zaproszeń, dashboard „Start”, baner paczki z zakładkami Przegląd/Zmiany/Ustawienia, automatyczny sync
> z changelogiem, mody opcjonalne, status serwera, ustawienia launchera, PL/EN, self-update. Po stronie serwera:
> statyczny hosting + Drasl + CLI pack-builder (TypeScript) oraz **lokalne środowisko Docker symulujące VPS**.
> Decyzja: [ADR-0005](../01-project/decisions/ADR-0005.md).

## Kontekst

Etap 6. Zakres ustalony z właścicielem 2026-12-11 (discovery MVP, 2 rundy). Cel: znajomi grają w pierwszą paczkę
na serwerze właściciela, a ryzykowne elementy (Drasl + authlib-injector, instalacja NeoForge, sync) są sprawdzone.

## Szczegóły

### W MVP
| Obszar | Funkcje |
|--------|---------|
| Konta | F-13 logowanie kontem Blop (Drasl) + authlib-injector · F-14 rejestracja z kodem zaproszenia · F-18 link `blop://invite/…` |
| Paczki | F-03 katalog z VPS · F-04 instalacja (MC + loader + Java + mody) · F-05 sync · F-17 changelog · F-20 czyszczenie `mods/` · F-10 mody opcjonalne |
| Granie | F-07 uruchomienie gry · F-06 RAM/JVM per paczka · F-19 status serwera na banerze |
| UI | F-24 dashboard „Start” · F-25 (częściowo) zakładki **Przegląd, Zmiany, Ustawienia** · F-28 ustawienia launchera · F-27 PL + EN |
| Launcher | F-08 self-update (w tle, instalacja przy restarcie) |
| Platformy | Windows (NSIS) + Linux (AppImage, .deb, skrypt `install-launcher.sh`; AUR odrzucony 2026-12-13) — [ADR-0008](../01-project/decisions/ADR-0008.md) |
| Loadery | **Fabric, NeoForge** |
| Serwer | statyczny hosting (`catalog.json`, manifesty, pliki), **Drasl** z `RequireInvite`, **CLI pack-builder** (TS/Node), serwer gry z authlib-injector |
| Dev | **docker-compose symulujący VPS** (R-19): hosting, Drasl, pack-builder, testowy serwer MC |

Zachowanie podczas gry w MVP: launcher się minimalizuje (bez zasobnika, bez okna crasha).

### Po MVP (kolejność do ustalenia)
- Loadery: **Forge 1.13+**, potem **Forge 1.12.2** (Java 8, format legacy).
- F-15 połączenie z Microsoft (OIDC Drasl) + F-16 import nicku premium — po spike'u Drasl/Entra.
- F-23 zasobnik podczas gry + okno crasha, F-26 logi na VPS.
- F-25 zakładki **Mody** i **Serwer**; F-21 znajomi online; F-22 zmiana skina (V-11).
- F-09 naprawa instancji, F-11 auto-połączenie z serwerem, F-12 wiele kont.

### Kamienie milowe
Spike'i i niewiadome przypisane do kamieni: [implementation-readiness](../08-architecture/implementation-readiness.md).
| # | Kamień | Zawartość | Weryfikuje |
|---|--------|-----------|------------|
| M0 | Środowisko | docker-compose VPS (Caddy, Drasl, pack-builder, serwer MC Fabric + authlib-injector), szkielet Tauri + Svelte, CI build Win/Linux | R-19, ADR-0002/0004 |
| M1 | Rdzeń vanilla | meta, pobieranie z hashami, Java runtime, uruchomienie vanilla | mc-* |
| M2 | Konta | logowanie/rejestracja Drasl z kodem, authlib-injector, wejście na testowy serwer | ADR-0003 |
| M3 | Paczki + Fabric | catalog, manifest, sync, mody opcjonalne, pack-builder end-to-end | R-05…R-07 |
| M4 | NeoForge | instalator z processorami | R-12 |
| M5 | UI | dashboard, baner + zakładki, ustawienia, status serwera, i18n wg makiet | V-01…V-10 |
| M6 | Wydanie | self-update, podpisy, GitHub pre-release → **zamknięta beta 2–3 osoby** → 1.0 | R-09 |

### Kryteria „gotowe” (beta → 1.0)
- [ ] Znajomy z linkiem zaproszenia instaluje launcher, zakłada konto i wchodzi na serwer w < 10 min (poza pobieraniem).
- [ ] Zmiana paczki w pack-builderze → u graczy aktualizacja przy następnym GRAJ, z changelogiem.
- [ ] Nowe wydanie na GitHub → launcher aktualizuje się sam na Windows i Linux.
- [ ] Paczki Fabric i NeoForge działają na obu systemach.
- [ ] Beta 2–3 osób bez blokujących błędów.

## Wpływ na launcher

- Architektura (etap 8) musi od początku przewidzieć: abstrakcję loaderów (Forge dojdzie później), i18n, rozszerzalne zakładki paczki,
  miejsce na zasobnik/crash i logi.
- Kolejność wdrożenia (etap 9) wg kamieni M0–M6.

## Otwarte pytania

- [x] Pierwsza paczka do bety → **Fabric, najnowsza 1.21.x** (2026-12-11) — także przykładowa paczka w Dockerze.
- [x] Testowy serwer MC w Dockerze → `itzg/minecraft-server` + authlib-injector w `server/game/` (2026-12-11, [ADR-0007](../01-project/decisions/ADR-0007.md)).

## Powiązane

- [Funkcjonalności](features.md) — źródło listy.
- [ADR-0005](../01-project/decisions/ADR-0005.md) — decyzja o zakresie.
- [Wymagania](../01-project/requirements.md) — pokrycie.
- [Architektura](../08-architecture/architecture-overview.md) — co musi wspierać MVP.
- [Serwer VPS](../08-architecture/vps-server.md) — infrastruktura MVP i środowisko Docker.
