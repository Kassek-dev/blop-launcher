---
id: instance-settings
title: Ustawienia instancji (per paczka)
category: launcher
status: draft
updated: 2026-12-11
depends_on: [modpack-manifest]
related: [mc-launch-process, mc-java-runtime, mod-sync]
sources: []
---

# Ustawienia instancji (per paczka)

> **TL;DR:** Każda paczka ma ustawienia: RAM, argumenty JVM, Java, rozdzielczość, zachowanie launchera.
> Wartości domyślne przychodzą z manifestu (od właściciela), gracz może je nadpisać lokalnie.

## Kontekst

Realizuje [R-08](../01-project/requirements.md). Różne paczki mają różne potrzeby (lekka vs ciężka z 300 modami).

## Szczegóły

### Hierarchia wartości
`globalne ustawienia launchera` → `defaults z manifestu paczki` → `nadpisania gracza dla instancji` (wygrywa ostatnie).

### Lista ustawień (propozycja)
| Ustawienie | Domyślnie | Uwagi |
|------------|-----------|-------|
| Pamięć max (`-Xmx`) | z manifestu (`recommended`) | suwak; ostrzeżenie gdy > ~75% RAM systemu |
| Pamięć min (`-Xms`) | z manifestu | ukryte w „Zaawansowane” |
| Argumenty JVM | z manifestu | pole tekstowe, dopisywane po domyślnych |
| Java | auto (wg wersji MC) | lub własna ścieżka — [mc-java-runtime](../02-minecraft/mc-java-runtime.md) |
| Rozdzielczość / pełny ekran | 854×480 / nie | feature `has_custom_resolution` |
| Auto-połącz z serwerem | z manifestu | Quick Play |
| Zmienne środowiskowe, wrapper (np. `gamemoderun`, `prime-run`) | brak | zaawansowane, Linux |
| Mody opcjonalne | wg manifestu | przełączniki w zakładce Ustawienia paczki (F-10, 2026-12-11) — [mod-sync](mod-sync.md) |
| Po uruchomieniu gry | zminimalizuj launcher | globalne lub per instancja |

## Wpływ na launcher

- Model `InstanceSettings` z jawnie rozróżnionymi „wartość z manifestu” vs „nadpisane” (przycisk „przywróć domyślne”).
- Walidacja RAM względem pamięci systemu.
- Ustawienia trafiają do [procesu uruchamiania](../02-minecraft/mc-launch-process.md).

## Otwarte pytania

- [x] Wymuszanie → **tylko minimalny RAM** (`memory.minMb`, suwak nie schodzi niżej); argumenty JVM i reszta to wartości domyślne (2026-12-11, [ADR-0006](../01-project/decisions/ADR-0006.md)).
- [x] Profile wydajności czy suwak? → **suwak RAM w GB z zaznaczoną rekomendacją właściciela**, ostrzeżeniami i „Przywróć domyślne” (2026-12-11).

## Powiązane

- [Manifest paczki](../03-modding/modpack-manifest.md) — sekcja `defaults`.
- [Proces uruchamiania](../02-minecraft/mc-launch-process.md) — konsument ustawień.
- [Java](../02-minecraft/mc-java-runtime.md) — wybór JRE.
- [Synchronizacja](mod-sync.md) — mody opcjonalne i `instance.json`.
