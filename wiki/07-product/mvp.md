---
id: mvp
title: Zakres MVP
category: product
status: verified
updated: 2026-12-14
depends_on: [features]
related: [ADR-0005, requirements, architecture-overview, vps-server]
sources: [https://github.com/Kassek-dev/blop-launcher/releases, https://v2.tauri.app/plugin/updater/]
---

# Zakres MVP

> **TL;DR:** Blop Launcher 0.x (beta) na **Windows + Linux**, loadery **Fabric + NeoForge**, konta Blop (Drasl)
> z kodami zaproszeń, dashboard „Start”, baner paczki z zakładkami Przegląd/Zmiany/Ustawienia, automatyczny sync
> z changelogiem, mody opcjonalne, status serwera, ustawienia launchera, PL/EN, self-update. Po stronie serwera:
> statyczny hosting + Drasl + CLI pack-builder (TypeScript) oraz **lokalne środowisko Docker symulujące VPS**.
> Decyzja: [ADR-0005](../01-project/decisions/ADR-0005.md). **Stan:** MVP wydane jako **0.1.0** (2026-12-12); kolejne wersje
> do 0.7.0 (2026-12-14) poszły dalej niż plan „po MVP” — beta = zwykłe wydania 0.x (decyzja właściciela).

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
| Platformy | Windows (NSIS) + Linux (AppImage, .deb) — [ADR-0008](../01-project/decisions/ADR-0008.md); później (0.5.0) skrypt `install-launcher.sh` zamiast odrzuconego AUR |
| Loadery | **Fabric, NeoForge** |
| Serwer | statyczny hosting (`catalog.json`, manifesty, pliki), **Drasl** z `RequireInvite`, **CLI pack-builder** (TS/Node; od 0.2.0 serwer zarządzany przez `blopctl`, od 0.5.0 `blopctl pack` w Rust zamiast pack-buildera), serwer gry z authlib-injector |
| Dev | **docker-compose symulujący VPS** (R-19): hosting, Drasl, pack-builder, testowy serwer MC |

Zachowanie podczas gry w MVP: wg planu launcher się minimalizuje (bez zasobnika, bez okna crasha); w praktyce okno awarii
(bez wysyłki) domknięto w M5, a zasobnik wszedł już do 0.1.0.

### Po MVP — plan z 2026-12-11 i realizacja
| Plan | Stan (2026-12-14) |
|------|-------------------|
| Loadery: **Forge 1.13+**, potem **Forge 1.12.2** (Java 8, format legacy) | ✅ 0.5.0 — Forge od 1.12.2 jednym instalatorem z NeoForge |
| F-15 połączenie z Microsoft (OIDC Drasl) + F-16 import nicku premium | ⏳ po 1.0.0 ([ADR-0018](../01-project/decisions/ADR-0018.md)) |
| F-23 zasobnik podczas gry + okno crasha, F-26 logi na VPS | ✅ 0.1.0 |
| F-25 zakładki **Mody** i **Serwer**; F-21 znajomi online; F-22 zmiana skina (V-11) | ✅ 0.1.0 (Mody, znajomi, skin); zakładka „Serwer” odrzucona (2026-12-14) — dane serwera w Przeglądzie; peleryny 0.5.0 |
| F-09 naprawa instancji, F-11 auto-połączenie z serwerem, F-12 wiele kont | ✅ F-09 i F-11 już w MVP; F-12 po 1.0.0 |

Poza pierwotnym planem doszły m.in.: ogłoszenia (0.1.2), `blopctl` (0.2.0), serwer gry i folder danych (0.3.0),
„Dołącz do znajomego” i powiadomienia (0.4.x), ikony paczek i peleryny (0.5.0), paczki lokalne (0.6.0), paczki ze
znajomymi (0.7.0) — szczegóły w [features](features.md).

### Kamienie milowe
Spike'i i niewiadome przypisane do kamieni: [implementation-readiness](../08-architecture/implementation-readiness.md).
| # | Kamień | Zawartość | Weryfikuje | Stan |
|---|--------|-----------|------------|------|
| M0 | Środowisko | docker-compose VPS (Caddy, Drasl, pack-builder, serwer MC Fabric + authlib-injector), szkielet Tauri + Svelte, CI build Win/Linux | R-19, ADR-0002/0004 | ✅ 2026-12-11 |
| M1 | Rdzeń vanilla | meta, pobieranie z hashami, Java runtime, uruchomienie vanilla | mc-* | ✅ |
| M2 | Konta | logowanie/rejestracja Drasl z kodem, authlib-injector, wejście na testowy serwer | ADR-0003 | ✅ 2026-12-11 (test właściciela) |
| M3 | Paczki + Fabric | catalog, manifest, sync, mody opcjonalne, pack-builder end-to-end | R-05…R-07 | ✅ 2026-12-11 (test właściciela) |
| M4 | NeoForge | instalator z processorami | R-12 | ✅ 2026-12-11 (Linux + Windows) |
| M5 | UI | dashboard, baner + zakładki, ustawienia, status serwera, i18n wg makiet | V-01…V-10 | ✅ potwierdzone przez właściciela 2026-12-11; 🧑 szybki test okna awarii i limitu pobierania |
| M6 | Wydanie | self-update, podpisy, GitHub pre-release → **zamknięta beta 2–3 osoby** → 1.0 | R-09 | ✅ 0.1.0…0.7.0 na GitHub Releases, samoaktualizacja sprawdzona; beta = zwykłe wydania 0.x (decyzja właściciela); 1.0 jeszcze nie |

### Kryteria „gotowe” (beta → 1.0)
- [ ] Znajomy z linkiem zaproszenia instaluje launcher, zakłada konto i wchodzi na serwer w < 10 min (poza pobieraniem) — ⚠️ brak zapisanego pomiaru.
- [x] Zmiana paczki w pack-builderze → u graczy aktualizacja przy następnym GRAJ, z changelogiem (M3, 2026-12-11; dziś `blopctl pack release`).
- [x] Nowe wydanie na GitHub → launcher aktualizuje się sam na Windows i Linux (0.1.0 → 0.1.1, Windows i AppImage, 2026-12-12).
- [x] Paczki Fabric i NeoForge działają na obu systemach (M3/M4, 2026-12-11).
- [ ] Beta 2–3 osób bez blokujących błędów — ⚠️ brak zapisu w CHANGES/TODO; serwer produkcyjny działa od 2026-12-12/13.

## Wpływ na launcher

- Architektura (etap 8) musi od początku przewidzieć: abstrakcję loaderów (Forge dojdzie później), i18n, rozszerzalne zakładki paczki,
  miejsce na zasobnik/crash i logi.
- Kolejność wdrożenia (etap 9) wg kamieni M0–M6 — zrealizowana; dalsze wersje planowane osobnymi ADR (0.6.0: [ADR-0010](../01-project/decisions/ADR-0010.md)/[ADR-0015](../01-project/decisions/ADR-0015.md), 0.7.0: [ADR-0016](../01-project/decisions/ADR-0016.md)/[ADR-0017](../01-project/decisions/ADR-0017.md), 0.8.0: [ADR-0018](../01-project/decisions/ADR-0018.md)).

## Otwarte pytania

- [x] Pierwsza paczka do bety → **Fabric, najnowsza 1.21.x** (2026-12-11) — także przykładowa paczka w Dockerze.
- [x] Testowy serwer MC w Dockerze → `itzg/minecraft-server` + authlib-injector w `server/game/` (2026-12-11, [ADR-0007](../01-project/decisions/ADR-0007.md)).
- [ ] Kiedy 1.0.0 — jakie kryterium poza panelem www (F-48)? Czy kryteria „gotowe” wyżej nadal obowiązują (zwłaszcza beta 2–3 osób)?

## Powiązane

- [Funkcjonalności](features.md) — źródło listy.
- [ADR-0005](../01-project/decisions/ADR-0005.md) — decyzja o zakresie.
- [Wymagania](../01-project/requirements.md) — pokrycie.
- [Architektura](../08-architecture/architecture-overview.md) — co musi wspierać MVP.
- [Serwer VPS](../08-architecture/vps-server.md) — infrastruktura MVP i środowisko Docker.
