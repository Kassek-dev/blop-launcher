---
id: vision
title: Wizja projektu
category: project
status: draft
updated: 2026-12-11
depends_on: []
related: [requirements, glossary, architecture-overview]
sources: []
---

# Wizja projektu

> **TL;DR:** Blop Launcher to prywatny launcher Minecraft Java Edition dla grupy znajomych: instalujesz, logujesz się
> (premium albo offline), wybierasz paczkę modów z listy na serwerze właściciela i grasz — bez ręcznego
> instalowania loaderów, modów i configów.

## Kontekst

Ręczne przygotowanie modowanego Minecrafta (właściwa wersja gry, loader, kilkadziesiąt modów w zgodnych
wersjach, configi) jest dla większości znajomych barierą. Istniejące launchery (Prism, CurseForge App,
Modrinth App, ATLauncher) to rozwiązują, ale nie dają **centralnego sterowania paczkami** przez jedną osobę
(właściciela VPS) ani spójnego doświadczenia „kliknij i graj” dla konkretnej grupy.

## Szczegóły

### Dla kogo
- **Gracz (znajomy)** — chce jak najmniej konfiguracji: login → paczka → Graj. Może być bez konta premium.
- **Właściciel (admin)** — definiuje paczki na swoim VPS, aktualizuje mody, ustawia domyślne parametry.

### Główna obietnica
1. Jedna instalacja, automatyczne aktualizacje samego launchera.
2. Paczki zawsze zsynchronizowane z tym, co jest na serwerze.
3. Działa z kontem Microsoft i bez niego.
4. Rozsądne ustawienia domyślne (RAM, JVM) per paczka, z możliwością nadpisania.

### Poza zakresem (na teraz)
- Bedrock Edition, konsole.
- Publiczna platforma / marketplace modów.
- Hosting serwerów gry z poziomu launchera (do rozważenia później).

## Wpływ na launcher

- Priorytet UX: minimum kroków do „Graj”, ukrywanie szczegółów technicznych za „Zaawansowane”.
- Konfiguracja paczek po stronie serwera, nie gracza — zob. [manifest paczki](../03-modding/modpack-manifest.md).
- Lista wymagań: [requirements](requirements.md).

## Otwarte pytania

- [x] Nazwa produktu → **Blop Launcher**; identyfikator techniczny `blop-launcher` (2026-12-11)
- [x] Ilu graczy? → **do 10** (2026-12-11) — bez specjalnych optymalizacji wydajności.
- [x] Czy launcher ma też wspierać vanilla i własne paczki? → **nie, tylko paczki z VPS** ([R-16](requirements.md), 2026-12-11).
- [x] Czy paczki są powiązane z serwerem gry? → **tak** — w UI paczka = „serwer” (glossary); auto-connect po MVP (F-11).

## Powiązane

- [Wymagania](requirements.md) — konkretna lista wymagań wynikająca z wizji.
- [Słownik](glossary.md) — pojęcia używane w całej wiki.
- [Architektura — przegląd](../08-architecture/architecture-overview.md) — jak wizja przekłada się na komponenty.
