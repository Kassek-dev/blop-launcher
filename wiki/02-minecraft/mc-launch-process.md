---
id: mc-launch-process
title: Proces uruchamiania gry
category: minecraft
status: verified
updated: 2026-12-14
depends_on: [mc-version-manifest, mc-game-files, mc-java-runtime]
related: [mc-auth-microsoft, mc-auth-offline, instance-settings, mod-loaders]
sources: [https://minecraft.wiki/w/Client.json, https://minecraft.wiki/w/Quick_Play, https://piston-meta.mojang.com/mc/game/version_manifest_v2.json, https://piston-meta.mojang.com/v1/packages/3a6156214e8e872d28b5b9e8a0ec6d668db7508c/26.4.json, https://piston-meta.mojang.com/v1/packages/0cf08675e8ca56593f47d784776cb6cd39d1fde6/1.21.11.json, https://piston-meta.mojang.com/v1/packages/832d95b9f40699d4961394dcf6cf549e65f15dc5/1.12.2.json, https://raw.githubusercontent.com/PrismLauncher/PrismLauncher/develop/launcher/minecraft/MinecraftInstance.cpp, https://raw.githubusercontent.com/PrismLauncher/PrismLauncher/develop/launcher/minecraft/auth/MinecraftAccount.h, https://raw.githubusercontent.com/PrismLauncher/PrismLauncher/develop/launcher/minecraft/auth/MinecraftAccount.cpp]
---

# Proces uruchamiania gry

> **TL;DR:** Uruchomienie = `java <jvm args> <mainClass> <game args>`, gdzie argumenty pochodzą z version JSON
> (po scaleniu z loaderem i ewaluacji `rules`), a placeholdery `${...}` wypełnia launcher danymi konta i instancji.
> Auto-dołączenie do serwera: Quick Play `--quickPlayMultiplayer <host:port>` (od 1.20 / 23w14a).

## Kontekst

To serce launchera. Wszystkie wcześniejsze kroki (pliki, Java, konto, mody) zbiegają się tutaj.

## Szczegóły

### Kolejność kroków
1. Rozwiąż version JSON (vanilla + loader przez `inheritsFrom`).
2. Upewnij się, że wszystko jest pobrane i zweryfikowane (biblioteki, jar, assety, JRE, mody).
3. Odśwież token konta — [mc-auth-microsoft](mc-auth-microsoft.md) (u nas: sesja Drasl).
4. Rozpakuj natives (tylko stary format, < 1.19-pre1 — [mc-game-files](mc-game-files.md)).
5. Zbuduj classpath: biblioteki (po regułach, bez duplikatów — wersja loadera wygrywa) + jar klienta.
6. Zbuduj argumenty JVM: z version JSON + ustawienia instancji (`-Xmx`, `-Xms`, własne) — [instance-settings](../04-launcher/instance-settings.md).
7. Zbuduj argumenty gry, podstaw placeholdery.
8. Uruchom proces z `cwd = gameDir`, przechwyć stdout/stderr do konsoli/logów.

### Placeholdery (z version JSON-ów 1.12.2, 1.21.11, 26.4)
| Placeholder | Wartość |
|-------------|---------|
| `${auth_player_name}` | nick |
| `${auth_uuid}` | UUID gracza (bez myślników) |
| `${auth_access_token}` | token MC (offline: dowolny niepusty string); `${auth_session}` — do 1.6.x (`--session`) |
| `${auth_xuid}`, `${clientid}` | XUID z Xbox / client id (premium; u nas `0`) — w `arguments.game` (`--xuid`, `--clientId`) od 1.18 (brak w 1.17, jest w 1.18.2) |
| `${user_type}` | `--userType ${user_type}`; **usunięte z argumentów gry od 25w31a (1.21.9)** — patrz niżej |
| `${user_properties}` | stare wersje, m.in. 1.7.10 (`--userProperties`; brak w 1.12.2), u nas `{}` |
| `${version_name}`, `${version_type}` | id wersji, typ |
| `${game_directory}` | folder instancji |
| `${assets_root}`, `${assets_index_name}` | `shared/assets`, `assetIndex.id`; `${game_assets}` do 1.6.x |
| `${natives_directory}`, `${classpath}`, `${classpath_separator}` | natives, classpath, `;` lub `:` |
| `${launcher_name}`, `${launcher_version}` | `blop-launcher`, wersja launchera (`-Dminecraft.launcher.brand/version`) |
| `${library_directory}` | (Forge/NeoForge) folder bibliotek |
| `${resolution_width}`, `${resolution_height}` | gdy feature `has_custom_resolution` |
| `${quickPlayPath}` | ścieżka logu Quick Play (feature `has_quick_plays_support`) |
| `${quickPlayMultiplayer}` / `${quickPlaySingleplayer}` / `${quickPlayRealms}` | adres serwera / nazwa folderu świata / ID Realmu |

### `user_type`
- Do 1.21.8 argumenty gry zawierają `--userType ${user_type}`; od 25w31a/1.21.9 (także 26.x) Mojang go nie przekazuje
  (sprawdzone na version JSON-ach: 1.21.8 ma, 1.21.9 nie ma).
- Wartości nie są dokumentowane przez Mojang. Prism Launcher (`MinecraftAccount::typeString`) przekazuje `msa` dla kont
  Microsoft i `offline` dla offline; historycznie `legacy`/`mojang` (komentarz w kodzie Prism).
- `blop-core`: konto Blop (Drasl + authlib-injector) → `mojang`, tryb dev offline → `legacy`. Wpływa tylko na wersje ≤ 1.21.8.

### Features w regułach argumentów
`is_demo_user`, `has_custom_resolution`, `has_quick_plays_support`, `is_quick_play_singleplayer`,
`is_quick_play_multiplayer`, `is_quick_play_realms` — launcher decyduje, które są `true` (minecraft.wiki Client.json).

### Quick Play (od 1.20, snapshot 23w14a)
- `--quickPlayMultiplayer <adres serwera>` — dołącza do serwera; `--quickPlaySingleplayer [<folder świata>]`;
  `--quickPlayRealms <id>`; `--quickPlayPath <ścieżka>` — gdzie gra zapisze log (względnie do katalogu gry).
- Log: tablica JSON z jednym wpisem `{type, id, name, lastPlayedTime, gamemode}`, zapisywany po udanym dołączeniu.
- Format adresu: minecraft.wiki podaje tylko „server address”; Prism przekazuje `host:port`.
- Wersje < 1.20 nie mają tych argumentów w version JSON. Prism wtedy dopisuje stare `--server <host> --port <port>`.

### Argumenty JVM w nowych wersjach (z version JSON)
- 1.19 – 1.21.11: `-Djava.library.path`, `-Djna.tmpdir`, `-Dorg.lwjgl.system.SharedLibraryExtractPath`,
  `-Dio.netty.native.workdir` — wszystkie `=${natives_directory}`.
- 26.1: dodatkowo `--sun-misc-unsafe-memory-access=allow`, `--enable-native-access=ALL-UNNAMED`.
- 26.2+: natives w podkatalogach `${natives_directory}/java|jna|lwjgl|netty`; 26.3/26.4: `-XX:StackShadowPages=32`,
  `--add-exports java.base/jdk.internal.misc=ALL-UNNAMED` (bez `--sun-misc-unsafe-memory-access`).
- 26.x: `arguments.default-user-jvm` (RAM/GC) — tylko domyślne wartości dla pola użytkownika
  ([mc-version-manifest](mc-version-manifest.md)).
- `<1.13` (np. 1.12.2): brak `arguments.jvm` — launcher sam dodaje `-Djava.library.path=… -cp …`.

### Sprawdzone w M1 (2026-12-11, `blop-core::launch`, gra 1.21.4 na Linuksie)
- Kolejność argumentów: agenci (`-javaagent`, authlib-injector) → `-Xmx/-Xms` → argumenty JVM gracza/paczki → `arguments.jvm` z version JSON
  (kończą się `-cp ${classpath}`) → argument logowania (`-Dlog4j.configurationFile=<shared/assets/log_configs/<id>>`) → `mainClass` → `arguments.game`.
- 1.19+: biblioteki natywne (`…:natives-linux`, `natives-windows`, `-arm64`, `-x86`) idą na classpath, LWJGL sam rozpakowuje właściwą do
  `-Dorg.lwjgl.system.SharedLibraryExtractPath=${natives_directory}`.
- Tryb offline (tylko dev): UUID v3 z `OfflinePlayer:<nick>`, token `0`, `user_type=legacy` — gra startuje, świat jednoosobowy działa.
- Log gry z konfiguracją Mojanga jest w **formacie XML log4j** (`<log4j:Event …>`) — do wyświetlania/wysyłki trzeba go parsować.
- Błąd `Narrator … Failed to load library flite` na Linuksie jest normalny (brak syntezatora mowy).

### Zgodność z kodem (stan 2026-12-14)
- Stary format natives **jest obsługiwany** (`launch::extract_natives`, wywoływane w `play.rs` przed każdym startem) —
  wcześniejsza notatka „nieobsługiwane w MVP” była nieaktualna.
- `Features::get`: `has_quick_plays_support` i `is_quick_play_multiplayer` = „jest serwer do dołączenia”;
  `quickPlayPath` = `quickPlay/log.json`; singleplayer/realms/demo zawsze `false`. `${quickPlaySingleplayer}` i
  `${quickPlayRealms}` nie są podstawiane (nieużywane).
- Adres Quick Play z manifestu paczki (`server`, „Dołącz do znajomego” ADR-0013) — przekazywany bez zmian.
- Minecraft 26.2 i 26.3 mają w version JSON te same argumenty Quick Play co 1.21.11; na NeoForge 26.3 gra łączy się
  przez `--quickPlayMultiplayer` (log gry, 2026-12-15).
- **Luka**: dla wersji < 1.20 (Forge 1.12.2–1.19.x) auto-połączenie nie zadziała — kod nie dodaje `--server/--port`.
- `default-user-jvm` ignorowane (zob. [mc-version-manifest](mc-version-manifest.md)).
- Na 26.2+ podkatalogi natives tworzy gra — `natives_dir` = `instances/<id>/natives`, bez zmian w kodzie.

## Wpływ na launcher

- Moduł „LaunchBuilder” testowalny jednostkowo (wejście: JSON + kontekst → lista argumentów) — jest (`build_command`).
- Tokenu nie logować (maskowanie w konsoli i logach — `display_masked`).
- „Połącz z serwerem po starcie” przez Quick Play dla 1.20+; dla starszych wersji ewentualnie `--server/--port`.
- Monitorowanie procesu: status „gra działa”, wykrywanie crasha (kod wyjścia, `crash-reports/`).
- Log Quick Play (`quickPlay/log.json`) można wykorzystać do potwierdzenia, że gracz faktycznie dołączył do serwera.

## Otwarte pytania

- [x] Czy launcher ma się chować po starcie gry? → **chowa się do zasobnika**, wraca po zamknięciu gry, przy crashu pokazuje okno z „Wyślij log” (V-09, 2026-12-11).
- [x] Konsola logów → brak w głównym UI; logi wysyłane na VPS przy crashu (R-17).
- [x] `user_type` → niedokumentowane; Prism: `msa`/`offline`; od 1.21.9 nie trafia do gry. U nas `mojang` (Drasl) — wystarcza (2026-12-14).
- [ ] Czy dodać fallback `--server <host> --port <port>` dla paczek < 1.20 (Forge 1.12.2–1.19.x), żeby auto-połączenie działało?
- [ ] Czy podstawiać `--quickPlaySingleplayer` (np. „wróć do ostatniego świata”)? Obecnie nie planowane.

## Powiązane

- [Manifest wersji](mc-version-manifest.md), [Pliki gry](mc-game-files.md), [Java](mc-java-runtime.md) — wejścia.
- [Konto Microsoft](mc-auth-microsoft.md), [Konto offline](mc-auth-offline.md) — dane do placeholderów.
- [Ustawienia instancji](../04-launcher/instance-settings.md) — RAM i argumenty.
- [Loadery](../03-modding/mod-loaders.md) — modyfikacje mainClass i argumentów.
