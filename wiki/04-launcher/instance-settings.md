---
id: instance-settings
title: Ustawienia instancji (per paczka)
category: launcher
status: verified
updated: 2026-12-23
depends_on: [modpack-manifest]
related: [mc-launch-process, mc-java-runtime, mod-sync]
sources: [https://minecraft.wiki/w/Client.json]
---

# Ustawienia instancji (per paczka)

> **TL;DR:** Każda paczka ma ustawienia: RAM, argumenty JVM, Java, rozdzielczość, auto-połączenie. Domyślne
> wartości przychodzą z manifestu (od właściciela), gracz nadpisuje je lokalnie w `instance.json` → `settings`
> (zapisywane są **tylko** nadpisania). Wymuszane jest wyłącznie minimum RAM (`memory.minMb`).

## Kontekst

Realizuje [R-08](../01-project/requirements.md). Różne paczki mają różne potrzeby (lekka vs ciężka z 300 modami).

## Szczegóły

Stan zgodny z kodem: `app/crates/blop-core/src/instance.rs` (`InstanceSettings`), `play.rs` (`prepare_pack` —
złożenie `LaunchSpec`), `launch/mod.rs` (`build_command`), `settings.rs`; UI: `app/src/lib/views/Server.svelte`.
Schematy: `schemas/instance.schema.json` (`$defs.overrides`), `schemas/launcher-settings.schema.json`.

### Hierarchia wartości
Dla paczek z serwera: `nadpisanie gracza (instance.json settings)` → `wartość z manifestu` → stała w kodzie.
Ustawienia globalne launchera (`settings.json` `defaults`) **nie** biorą udziału dla paczek z serwera —
`defaults.memoryMb` (brak = „Według paczki”) jest od 1.0.5 domyślny **dla wszystkich paczek** bez własnego ustawienia
(F-63, `play::pack_memory_mb`); paczki lokalne bez niego dostają 4096.

### Pola `instance.json` → `settings` (wszystkie opcjonalne; brak = wartość domyślna)
| Pole | Schemat | Skutek w kodzie (paczka z serwera) |
|------|---------|-----------------------------------|
| `memoryMb` | int ≥ 1024 | `-Xmx` = `memoryMb` ?? `defaults.memoryMb` ?? `memory.recommendedMb`, potem `max(…, memory.minMb)`; `-Xms` = `min(1024, Xmx)` |
| `jvmArgs` | string[] | **dopisywane** po `jvmArgs` z manifestu (nie zastępują ich) |
| `javaPath` | string | zastępuje Javę dobraną automatycznie ([mc-java-runtime](../02-minecraft/mc-java-runtime.md)) |
| `resolution` | `{width ≥ 320, height ≥ 240, fullscreen?}` | włącza feature `has_custom_resolution` w regułach `client.json`; bez niej 854×480; `fullscreen` **nieużywane** |
| `autoConnect` | bool | nadpisuje `server.autoConnect` z manifestu (domyślnie `false`); serwer przekazywany przez `--quickPlayMultiplayer` |
| `wrapper` | string (Linux, np. `gamemoderun`) | w schemacie i strukturze, **niezaimplementowane** w uruchamianiu |
| `env` | mapa zmiennych | w schemacie i strukturze, **niezaimplementowane** w uruchamianiu |

Kolejność argumentów JVM: agenci (authlib-injector) → `-Xmx` → `-Xms` → `jvmArgs` (manifest + gracz) →
argumenty JVM z `client.json` (`launch/mod.rs`).

Wybór modów opcjonalnych to osobne pole `optional` w `instance.json` (F-10) — [mod-sync](mod-sync.md).

### Quick Play i rozdzielczość — ograniczenia wersji
- `--quickPlayMultiplayer` jest dodawany wyłącznie przez reguły z `client.json` (feature
  `is_quick_play_multiplayer`). Te features istnieją od **1.20 (23w14a)** — dla starszych wersji (np. Forge 1.12.2)
  auto-połączenie nie zadziała, bo kod nie ma fallbacku na `--server`/`--port`.
- `has_custom_resolution` to feature reguł `arguments.game` w `client.json` ([Client.json](https://minecraft.wiki/w/Client.json)).

### UI (zakładka paczki, `Server.svelte`)
- Suwak RAM: minimum = `memory.minMb` zaokrąglone w górę do 512 MB (≥ 1024), maksimum = min(32 GB, RAM systemu − 2 GB);
  znacznik „zalecane” na `recommendedMb` i „globalne” na `defaults.memoryMb` (F-63), link „Jak globalne” / „Przywróć
  zalecane” kasuje własne ustawienie; ostrzeżenie gdy > RAM systemu − 4 GB lub < zalecanej wartości.
- Jeśli gracz zostawi wartość zalecaną i nie miał wcześniej nadpisania, `memoryMb` zapisuje się jako `null`
  (dalej śledzi manifest).
- Pola: argumenty JVM (tekst dzielony po białych znakach), rozdzielczość (szer./wys.), auto-połączenie.
  Brak pola na `javaPath`, `fullscreen`, `wrapper`, `env`.

### Ustawienia globalne (`settings.json`, `settings.rs`)
`language` (`system`/`pl`/`en`), `afterLaunch` (`minimize` domyślnie, `hide`, `keep`, `close`), `onClose`
(`quit`/`tray`), `autostart`, `download.limitKBps` (0 = bez limitu), `download.parallel` (1–16, domyślnie 6),
`defaults.memoryMb` / `java` / `javaPath`, `lastAccount`, `lastPack`, `seenCatalogSerial` (anti-rollback katalogu).
Nieznane pola są zachowywane (`extra`); uszkodzony plik → wartości domyślne, ale nigdy nie jest nadpisywany.

## Wpływ na launcher

- Model rozróżnia „z manifestu” vs „nadpisane” przez brak pola (`None`) — „Przywróć domyślne” = usunięcie pola.
- Gracz nie może usunąć argumentów JVM właściciela (tylko dopisać) — świadomy wybór czy przeoczenie?
- `wrapper`, `env`, `fullscreen` i `defaults.java/javaPath` są w kontrakcie, ale bez efektu — albo zaimplementować,
  albo oznaczyć w schemacie jako zarezerwowane.
- Paczki na wersje < 1.20 nie dostaną auto-połączenia.
- Ustawienia trafiają do [procesu uruchamiania](../02-minecraft/mc-launch-process.md).

## Otwarte pytania

- [x] Wymuszanie → **tylko minimalny RAM** (`memory.minMb`, suwak nie schodzi niżej); argumenty JVM i reszta to wartości domyślne (2026-12-11, [ADR-0006](../01-project/decisions/ADR-0006.md)).
- [x] Profile wydajności czy suwak? → **suwak RAM w GB z zaznaczoną rekomendacją właściciela**, ostrzeżeniami i „Przywróć domyślne” (2026-12-11).
- [ ] Czy `jvmArgs` gracza mają zastępować argumenty z manifestu (jak opis w schemacie „gracz może je nadpisać”), czy je uzupełniać (stan kodu)?
- [ ] Implementować `wrapper` / `env` / `fullscreen` / `javaPath` w UI w MVP, czy usunąć z kontraktu?
- [ ] Fallback `--server`/`--port` dla wersji < 1.20 (paczki Forge 1.12.2 z auto-połączeniem)? ⚠️ do weryfikacji, czy starsze wersje obsługują te argumenty.

## Powiązane

- [Manifest paczki](../03-modding/modpack-manifest.md) — `memory`, `jvmArgs`, `java`, `server`.
- [Proces uruchamiania](../02-minecraft/mc-launch-process.md) — konsument ustawień.
- [Java](../02-minecraft/mc-java-runtime.md) — wybór JRE.
- [Synchronizacja](mod-sync.md) — mody opcjonalne i `instance.json`.
