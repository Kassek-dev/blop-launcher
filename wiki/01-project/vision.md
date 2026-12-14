---
id: vision
title: Wizja projektu
category: project
status: verified
updated: 2026-12-14
depends_on: []
related: [requirements, glossary, architecture-overview]
sources: [https://github.com/Kassek-dev/blop-launcher/releases, https://github.com/unmojang/drasl]
---

# Wizja projektu

> **TL;DR:** Blop Launcher to prywatny launcher Minecraft Java Edition dla grupy znajomych: instalujesz, zakładasz
> konto Blop z kodem zaproszenia (własny serwer kont Drasl, bez potrzeby konta premium), wybierasz paczkę z serwera
> właściciela i grasz — bez ręcznego instalowania loaderów, modów i configów. Od 0.6.0 gracz może też składać własne
> paczki lokalne z Modrinth i (od 0.7.0) dzielić się nimi ze znajomymi.

## Kontekst

Ręczne przygotowanie modowanego Minecrafta (właściwa wersja gry, loader, kilkadziesiąt modów w zgodnych
wersjach, configi) jest dla większości znajomych barierą. Istniejące launchery (Prism, CurseForge App,
Modrinth App, ATLauncher) to rozwiązują, ale nie dają **centralnego sterowania paczkami** przez jedną osobę
(właściciela serwera) ani spójnego doświadczenia „kliknij i graj” dla konkretnej grupy.

## Szczegóły

### Dla kogo
- **Gracz (znajomy)** — chce jak najmniej konfiguracji: zaproszenie → konto Blop → paczka → Graj. Nie musi mieć
  konta premium ([ADR-0003](decisions/ADR-0003.md)).
- **Właściciel (admin)** — definiuje paczki na swoim serwerze programem `blopctl`, aktualizuje mody, ustawia domyślne
  parametry, prowadzi serwer gry i publikuje ogłoszenia ([ADR-0011](decisions/ADR-0011.md), [ADR-0012](decisions/ADR-0012.md)).

### Główna obietnica
1. Jedna instalacja, automatyczne aktualizacje samego launchera (GitHub Releases, [ADR-0008](decisions/ADR-0008.md)).
2. Paczki serwera zawsze zsynchronizowane z tym, co jest na serwerze (automatycznie przy „Graj”, z changelogiem).
3. Jedno konto dla wszystkich: konto Blop na serwerze Drasl (Yggdrasil + authlib-injector), ze skinami i pelerynami;
   połączenie z kontem Microsoft (OIDC) planowane po 1.0.0.
4. Rozsądne ustawienia domyślne (RAM, JVM) per paczka, z możliwością nadpisania.
5. Wspólna gra: znajomi online, „Dołącz” i zaproszenia do gry, serwer gry na paczkę ([ADR-0009](decisions/ADR-0009.md),
   [ADR-0013](decisions/ADR-0013.md)).
6. Swoboda gracza w granicach Modrinth: paczki lokalne, kopie paczek serwera, udostępnianie znajomym, propozycje dla
   admina ([ADR-0010](decisions/ADR-0010.md), [ADR-0016](decisions/ADR-0016.md)); od 0.8.0 import `.mrpack`
   ([ADR-0018](decisions/ADR-0018.md)).

### Stan (2026-12-14)
Wydane wersje 0.1.0…**0.7.0** (najnowsza 0.7.0 z 2026-12-14); serwer produkcyjny działa na `blopctl`. W toku 0.8.0
([ADR-0018](decisions/ADR-0018.md)); przed 1.0.0 panel www admina (F-48); po 1.0.0 wiele kont i Microsoft (F-12, F-15, F-16).

### Poza zakresem
- Bedrock Edition, konsole, macOS.
- Publiczna platforma / marketplace modów.
- Własne pliki `.jar` w paczkach lokalnych (odrzucone, [ADR-0018](decisions/ADR-0018.md) pkt 9).
- ~~Hosting serwerów gry~~ → zmienione: serwer gry na paczkę zarządzany przez `blopctl game` (0.3.0,
  [ADR-0012](decisions/ADR-0012.md)); z poziomu launchera nadal bez zarządzania serwerem.

## Wpływ na launcher

- Priorytet UX: minimum kroków do „Graj”, ukrywanie szczegółów technicznych za „Zaawansowane”.
- Paczki serwera konfigurowane po stronie serwera, nie gracza — zob. [manifest paczki](../03-modding/modpack-manifest.md);
  paczki lokalne gracza to osobny, jawnie oddzielony rodzaj (V-12).
- Lista wymagań: [requirements](requirements.md).

## Otwarte pytania

- [x] Nazwa produktu → **Blop Launcher**; identyfikator techniczny `blop-launcher` (2026-12-11)
- [x] Ilu graczy? → **do 10** (2026-12-11) — bez specjalnych optymalizacji wydajności.
- [x] Czy launcher ma też wspierać vanilla i własne paczki? → początkowo **nie, tylko paczki z VPS** (R-16, 2026-12-11);
  zmienione 2026-12-12/13 na **paczki lokalne** z Modrinth, także vanilla ([R-20](requirements.md), [ADR-0010](decisions/ADR-0010.md)).
- [x] Czy paczki są powiązane z serwerem gry? → **tak** — w UI paczka serwera = „serwer” ([glossary](glossary.md));
  auto-connect (F-11) w MVP przez Quick Play.

## Powiązane

- [Wymagania](requirements.md) — konkretna lista wymagań wynikająca z wizji.
- [Słownik](glossary.md) — pojęcia używane w całej wiki.
- [Architektura — przegląd](../08-architecture/architecture-overview.md) — jak wizja przekłada się na komponenty.
