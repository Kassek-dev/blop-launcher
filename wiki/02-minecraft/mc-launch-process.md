---
id: mc-launch-process
title: Proces uruchamiania gry
category: minecraft
status: draft
updated: 2026-12-11
depends_on: [mc-version-manifest, mc-game-files, mc-java-runtime]
related: [mc-auth-microsoft, mc-auth-offline, instance-settings, mod-loaders]
sources: [https://minecraft.wiki/w/Client.json, https://piston-meta.mojang.com/mc/game/version_manifest_v2.json]
---

# Proces uruchamiania gry

> **TL;DR:** Uruchomienie = `java <jvm args> <mainClass> <game args>`, gdzie argumenty pochodzą z version JSON
> (po scaleniu z loaderem i ewaluacji `rules`), a placeholdery `${...}` wypełnia launcher danymi konta i instancji.

## Kontekst

To serce launchera. Wszystkie wcześniejsze kroki (pliki, Java, konto, mody) zbiegają się tutaj.

## Szczegóły

### Kolejność kroków
1. Rozwiąż version JSON (vanilla + loader przez `inheritsFrom`).
2. Upewnij się, że wszystko jest pobrane i zweryfikowane (biblioteki, jar, assety, JRE, mody).
3. Odśwież token konta (premium) — [mc-auth-microsoft](mc-auth-microsoft.md).
4. Rozpakuj natives (jeśli dotyczy).
5. Zbuduj classpath: biblioteki (po regułach, bez duplikatów — wersja loadera wygrywa) + jar klienta.
6. Zbuduj argumenty JVM: z version JSON + ustawienia instancji (`-Xmx`, `-Xms`, własne) — [instance-settings](../04-launcher/instance-settings.md).
7. Zbuduj argumenty gry, podstaw placeholdery.
8. Uruchom proces z `cwd = gameDir`, przechwyć stdout/stderr do konsoli/logów.

### Placeholdery
| Placeholder | Wartość |
|-------------|---------|
| `${auth_player_name}` | nick |
| `${auth_uuid}` | UUID gracza (bez myślników) |
| `${auth_access_token}` | token MC (offline: dowolny niepusty string) |
| `${auth_xuid}`, `${clientid}` | XUID z Xbox / client id (premium; offline puste/0) |
| `${user_type}` | `msa` (premium) / `legacy` lub `mojang` (offline) ⚠️ do weryfikacji |
| `${version_name}`, `${version_type}` | id wersji, typ |
| `${game_directory}` | folder instancji |
| `${assets_root}`, `${assets_index_name}` | `shared/assets`, `assetIndex.id` |
| `${natives_directory}`, `${classpath}`, `${classpath_separator}` | natives, classpath, `;` lub `:` |
| `${launcher_name}`, `${launcher_version}` | `blop-launcher`, wersja launchera |
| `${library_directory}` | (Forge/NeoForge) folder bibliotek |
| `${resolution_width}`, `${resolution_height}` | gdy feature `has_custom_resolution` |
| `${quickPlayMultiplayer}` | (1.20+) auto-dołączenie do serwera ⚠️ do weryfikacji |

### Features w regułach argumentów
`is_demo_user`, `has_custom_resolution`, `has_quick_plays_support`, `is_quick_play_singleplayer`,
`is_quick_play_multiplayer`, `is_quick_play_realms` — launcher decyduje, które są `true`.

### Sprawdzone w M1 (2026-12-11, `blop-core::launch`, gra 1.21.4 na Linuksie)
- Kolejność argumentów: agenci (`-javaagent`, M2) → `-Xmx/-Xms` → argumenty JVM gracza/paczki → `arguments.jvm` z version JSON
  (kończą się `-cp ${classpath}`) → argument logowania (`-Dlog4j.configurationFile=<shared/assets/log_configs/<id>>`) → `mainClass` → `arguments.game`.
- 1.19+: biblioteki natywne (`…:natives-linux`, `natives-windows`, `-arm64`, `-x86`) idą na classpath, LWJGL sam rozpakowuje właściwą do
  `-Dorg.lwjgl.system.SharedLibraryExtractPath=${natives_directory}` — nie trzeba niczego rozpakowywać. Stare `natives` (< 1.19) — nieobsługiwane w MVP.
- Tryb offline (tylko dev): UUID v3 z `OfflinePlayer:<nick>`, token `0`, `user_type=legacy` — gra startuje, świat jednoosobowy działa.
- Log gry z konfiguracją Mojanga jest w **formacie XML log4j** (`<log4j:Event …>`) — do wyświetlania/wysyłki trzeba go parsować.
- Błąd `Narrator … Failed to load library flite` na Linuksie jest normalny (brak syntezatora mowy).

## Wpływ na launcher

- Moduł „LaunchBuilder” testowalny jednostkowo (wejście: JSON + kontekst → lista argumentów).
- Tokenu nie logować (maskowanie w konsoli i logach).
- Opcja „połącz z serwerem po starcie” przez Quick Play (jeśli paczka wskazuje serwer).
- Monitorowanie procesu: status „gra działa”, wykrywanie crasha (kod wyjścia, `crash-reports/`).

## Otwarte pytania

- [x] Czy launcher ma się chować po starcie gry? → **chowa się do zasobnika**, wraca po zamknięciu gry, przy crashu pokazuje okno z „Wyślij log” (V-09, 2026-12-11).
- [x] Konsola logów → brak w głównym UI; logi wysyłane na VPS przy crashu (R-17).

## Powiązane

- [Manifest wersji](mc-version-manifest.md), [Pliki gry](mc-game-files.md), [Java](mc-java-runtime.md) — wejścia.
- [Konto Microsoft](mc-auth-microsoft.md), [Konto offline](mc-auth-offline.md) — dane do placeholderów.
- [Ustawienia instancji](../04-launcher/instance-settings.md) — RAM i argumenty.
- [Loadery](../03-modding/mod-loaders.md) — modyfikacje mainClass i argumentów.
