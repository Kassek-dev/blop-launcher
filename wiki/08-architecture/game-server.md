---
id: game-server
title: Serwer gry (blopctl game)
category: architecture
status: verified
updated: 2026-12-14
depends_on: [ADR-0012, blopctl, modpack-manifest]
related: [pack-builder, vps-server, drasl-auth-server, ADR-0007, ADR-0011, deployment]
sources: [server/blopctl/src/game.rs, server/blopctl/src/render.rs, server/blopctl/src/report.rs, server/blopctl/src/service.rs, server/blopctl/src/config.rs, server/game/compose.yaml, https://docker-minecraft-server.readthedocs.io/en/latest/versions/java/, https://docker-minecraft-server.readthedocs.io/en/latest/types-and-platforms/server-types/forge/, https://docker-minecraft-server.readthedocs.io/en/latest/configuration/server-properties/, https://docker-minecraft-server.readthedocs.io/en/latest/configuration/jvm-options/, https://docker-minecraft-server.readthedocs.io/en/latest/sending-commands/commands/, https://docker-minecraft-server.readthedocs.io/en/latest/misc/healthcheck/, https://github.com/yushijinhun/authlib-injector/blob/develop/README.en.md, https://yushijinhun.github.io/authlib-injector/en/yggdrasil-server-technical-specification.html, https://github.com/unmojang/drasl/blob/v4.0.2/doc/usage.md, https://github.com/unmojang/drasl/blob/v4.0.2/doc/configuration.md]
---

# Serwer gry (blopctl game)

> **TL;DR:** `blopctl game` uruchamia serwer Minecraft na paczkę w kontenerze `itzg/minecraft-server` z authlib-injector
> (logowanie kontami Blop). Mody czyta z **tego samego podpisanego manifestu co launcher** — pola `side: "client"`
> i `serverFiles[]` (zgodne wstecz) zastąpiły osobny `export-server`. Timer `blop-game-watch` co ok. 2 min sprawdza katalog
> i przy nowej wersji paczki: synchronizacja modów → kopia świata → restart od razu albo po odliczaniu do 5 min na czacie.
> Działa tak samo na tej samej maszynie co usługi Blop (ServerA) i na osobnej (ServerB). Loadery: Fabric, NeoForge, Forge.
> **Zaimplementowane** od 0.3.0 (raport co 30 s od 0.4.0); produkcja: `initial-pack` na `bloppo.pl` (NeoForge 1.21.1, port 25565).

## Kontekst

[ADR-0012](../01-project/decisions/ADR-0012.md) ustala zakres (serwer na paczkę, aktualizacja przy wydaniu, kopie świata,
konsola, whitelista, ustawienia, statystyki, pre-generacja). Strona powstała jako projekt; od 2026-12-14 opisuje stan kodu
w [blopctl](blopctl.md) (`server/blopctl/src/game.rs`, `render.rs`, `report.rs`). Punkt wyjścia był testowy serwer
z dev-stacku (`server/game/compose.yaml`, spike S-1), który nadal służy do `./dev.sh game`.

## Szczegóły

### Role i przepływ

```mermaid
flowchart LR
  subgraph A[ServerA: usługi Blop]
    PB[blopctl pack release] --> CAT[packs./catalog.json + manifest\npodpisane Ed25519]
    D[Drasl auth.]
  end
  subgraph B[ServerB: serwer gry]
    W[blop-game-watch\nco ~2 min] -->|nowa wersja?| CAT
    W --> S[sync modów\nsha1/sha512] --> K[kopia świata] --> R[restart\nod razu / do 5 min]
    MC[itzg/minecraft-server\n+ authlib-injector] -->|hasJoined| D
  end
  L[Launcher gracza] --> CAT
  L -->|gra| MC
```

- Rola z [ADR-0011](../01-project/decisions/ADR-0011.md) pkt 14: `services`, `game` albo obie (`both`). Na jednej maszynie
  `blopctl` czyta katalog wprost z `public/`; na ServerB kreator pyta o **domenę ServerA**, **klucz publiczny katalogu**
  (z `blopctl status` na ServerA — bez zaufania „przy pierwszym użyciu”, zapisywany jako `catalog_key` w `blop.toml`)
  i token raportów, sprawdza katalog od razu.
- Między maszynami nie ma osobnego kanału: ServerB czyta to samo co launcher (katalog, manifest, pliki przez HTTPS), loguje
  graczy przez Drasl, a stan wysyła do huba (raport niżej). Anty-rollback: katalog z niższym `serial` niż ostatnio widziany jest odrzucany.

### Mody serwera: rozszerzenie manifestu (zgodne wstecz)

Launchery ≤ 0.2.0 ignorują nieznane pola manifestu, ale pobrałyby każdy wpis z `files[]`. Dlatego:

| Rodzaj moda | Gdzie w manifeście | Launcher | Serwer |
|-------------|--------------------|----------|--------|
| obie strony (domyślnie) | `files[]` | pobiera | pobiera |
| tylko klient (minimapy, shadery, menu) | `files[]` + `"side": "client"` | pobiera (stare też) | **pomija** |
| tylko serwer (Chunky, mody admina) | **`serverFiles[]`** (ten sam format wpisu) | nie widzi (stare też) | pobiera |
| configi | `overrides[]` | wg `policy` | tylko ścieżki `config/`, `defaultconfigs/` |
| configi tylko serwera | **`serverOverrides[]`** (z folderu `server-overrides/` paczki) | nie widzi | zawsze nadpisuje |

- `schemaVersion` zostaje 1 (pola opcjonalne); `schemas/manifest.schema.json` + `blop-core` mają `side`, `serverFiles`,
  `serverOverrides`; nowy launcher pomija wpisy `side: "server"` dla porządku.
- `blopctl pack` (dawniej pack-builder, [pack-builder](pack-builder.md)): strona z Modrinth w `pack.lock.json`
  (`client_side = unsupported` → `server`, `server_side = unsupported` → `client`, paczki zasobów/shadery → `client`),
  `side = "client" | "server" | "both"` w `pack.toml` ją nadpisuje; `pack add … --server-only` / `--client-only`.
- `blop-core`: `Side`, `FileEntry.side`, `Manifest.server_files`/`server_overrides`, `player_files()` (launcher)
  i `game_server_files()` (blopctl); nieznana wartość `side` = obie strony.
- Loader → zmienne itzg: `TYPE=FABRIC|NEOFORGE|FORGE` + `FABRIC_LOADER_VERSION|NEOFORGE_VERSION|FORGE_VERSION` (wersja
  z manifestu, zawsze konkretna) i `VERSION` (MC). itzg: bez `NEOFORGE_VERSION` bierze najnowszą nie-beta, bez `FORGE_VERSION`
  — „recommended” ([Forge/NeoForge w itzg](https://docker-minecraft-server.readthedocs.io/en/latest/types-and-platforms/server-types/forge/)) — dlatego ustawiamy je jawnie.
- Obraz Javy: `itzg/minecraft-server:2026.12.0-java{8,11,16,17,21,25}` — najmniejszy wariant ≥ `manifest.java.major`
  (np. 18 → `java21`, powyżej 25 → `java25`). Format tagu wydania `<release>-<java tag>` i lista wariantów Javy wg
  [dokumentacji itzg](https://docker-minecraft-server.readthedocs.io/en/latest/versions/java/) (pływające `java21`, `latest`, `stable` nie są używane).

### Synchronizacja i aktualizacja

`blopctl` sam układa `/var/lib/blop/game/<paczka>/data/mods` (bez mechanizmów pobierania modów z itzg) — te same sumy kontrolne
co launcher, ten sam podpis katalogu:

1. **Watch** (`blop-game-watch.timer`: 2 min po starcie maszyny i 2 min po końcu poprzedniego przebiegu; na maszynie z usługami
   też od razu po `pack release` — `systemctl start --no-block`): katalog → podpis → wersja paczki ≠ zainstalowana
   (`game/<paczka>/state.json`: `version`, `manifest_sha256`, `runtime`, `files` = ścieżka → sha1, `failed`, `updated`)?
   Blokada `game/.lock` — watch nie wchodzi w ręczną aktualizację.
2. **Przygotowanie bez przerwy w grze**: pobranie nowych plików do `game/<paczka>/staging/` z weryfikacją sha1/sha512.
3. **Czekanie na graczy**: RCON `list` (`docker compose exec -T game-<paczka> rcon-cli`; RCON w itzg jest domyślnie włączony,
   port nie jest wystawiany). Pusto → od razu. Ktoś gra → `say` z odliczaniem (5 min, 1 min, 30 s, 10 s; koniec wcześniej, gdy
   wszyscy wyjdą — sprawdzane co 20 s) i stan `updating` + `restartAt` w hubie (launcher pokazuje baner).
4. **Kopia świata**: `save-off` + `save-all flush` → tar świata do `/var/backups/blop/game/<paczka>/` (7 najnowszych) → `save-on`.
5. **Podmiana**: stop kontenera → usunięcie plików zarządzanych spoza nowej listy (pliki dodane lub zmienione ręcznie przez
   admina zostają) → przeniesienie ze `staging/` → configi → nowe `env` (loader/MC) → start.
6. **Sprawdzenie**: zdrowie kontenera (healthcheck obrazu — `mc-health`/`mc-monitor status`,
   [itzg healthcheck](https://docker-minecraft-server.readthedocs.io/en/latest/misc/healthcheck/)) w limicie 10 min.
   Nieudany start → **serwer zostaje wyłączony** (bez cofania modów; ADR-0012 pkt 14), w `state.json` wersja w `failed` —
   watch jej nie ponawia, dopóki admin nie uruchomi serwera (`game start`), nie wymusi (`game update --force`) albo nie wyjdzie
   nowsza wersja; raport `failed` do huba.

Ręcznie: `blopctl game update [<paczka>] [--now] [--force]`; `game status` pokazuje stan i odliczanie.

### Kontener i porty

- Usługa `game-<paczka>` w generowanym `/var/lib/blop/compose.yaml` (`restart: unless-stopped`, `stop_grace_period: 2m`);
  wspólna jednorazowa usługa `authlib` (`curlimages/curl:8.17.0` pobiera authlib-injector 1.2.8 z
  `authlib-injector.yushi.moe`, sha256 przypięty — ten sam co w `server/game/compose.yaml`, pilnuje test) do `game/.authlib`.
- Zmienne: `EULA=TRUE` (admin akceptuje [EULA](https://aka.ms/MinecraftEULA) w `game add` lub `--accept-eula`), `TYPE`,
  `VERSION`, wersja loadera, `MEMORY`, `UID`/`GID` = 1000, `ONLINE_MODE=TRUE`, `ENFORCE_SECURE_PROFILE=FALSE`,
  `ENABLE_WHITELIST`/`ENFORCE_WHITELIST` wg `whitelist`, `JVM_OPTS` z `-javaagent:/authlib/authlib-injector.jar=https://auth.<domena>/authlib-injector`
  (+ truststore dla domen `*.localhost`) i ustawienia gry z `[game.properties]`. `MEMORY` w itzg ustawia `-Xms` i `-Xmx`,
  `JVM_OPTS` przekazuje surowe argumenty JVM ([JVM options](https://docker-minecraft-server.readthedocs.io/en/latest/configuration/jvm-options/)).
- Porty: 25565, 25566, … (`game add` wybiera pierwszy wolny, można podać `--port`); wystawiony tylko port gry.
- authlib-injector: `-javaagent:{jar}={adres serwera uwierzytelniania}` ([README](https://github.com/yushijinhun/authlib-injector/blob/develop/README.en.md));
  Drasl podaje go jako `https://<BaseURL>/authlib-injector` ([Drasl usage](https://github.com/unmojang/drasl/blob/v4.0.2/doc/usage.md)).
  **Spike 2026-12-12**: adres wewnętrzny (`http://drasl:25585/…`) nic nie daje — Drasl wskazuje authlib-injectorowi swój publiczny
  BaseURL (mechanizm ALI, nagłówek `X-Authlib-Injector-API-Location` — [specyfikacja](https://yushijinhun.github.io/authlib-injector/en/yggdrasil-server-technical-specification.html)).
  W trybie `direct` na tej samej maszynie Caddy ma w sieci Dockera aliasy `auth.<domena>`/`packs.<domena>`, więc kontener gry trafia
  do niego bez pętli przez publiczny adres. **W trybie `proxy` aliasów nie ma** — kontener gry idzie przez publiczny DNS
  i zewnętrzne proxy (tak działa produkcja `bloppo.pl`). Domeny próbne `*.localhost` dostają truststore z lokalnym CA Caddy
  (usługa `truststore`, jak dev-stack).
- `ENFORCE_SECURE_PROFILE=FALSE`: Drasl zaleca `enforce-secure-profile=false`, gdy ma `SignPublicKeys = false`; nasz szablon
  zostawia domyślne `SignPublicKeys = true` ([konfiguracja Drasla](https://github.com/unmojang/drasl/blob/v4.0.2/doc/configuration.md)),
  a serwer i tak nie wymusza podpisanych profili — działa (CI: wejście gracza), ale zależność jest luźna (otwarte pytania).
- Adres w katalogu (`[server]` w `pack.toml` → manifest): `game add --address mc.bloppo.pl[:port]` na maszynie z usługami
  od razu robi `pack set-server` (trafia do launcherów z następnym `pack release`); bez `--address` albo na ServerB wypisuje
  komendę do wykonania na ServerA (`blopctl pack set-server <paczka> <adres> && blopctl pack release <paczka>`).
- `blop.toml`:

```toml
[[game]]
pack = "survival"
port = 25565
memory = "6G"
address = "mc.bloppo.pl:25565"   # opcjonalnie
whitelist = false
allow = []                 # gdy whitelist = true
ops = ["Kassek"]           # admin Blop dodawany zawsze (nie trzeba go wpisywać)
[game.properties]          # tylko klucze z listy niżej
difficulty = "normal"
```

Klucze `game config` (`config.rs`, `GAME_PROPERTIES`) → zmienne itzg: `difficulty`→`DIFFICULTY`, `mode`→`MODE`,
`hardcore`→`HARDCORE`, `pvp`→`PVP`, `seed`→`SEED`, `level-type`→`LEVEL_TYPE`, `max-players`→`MAX_PLAYERS`,
`view-distance`→`VIEW_DISTANCE`, `simulation-distance`→`SIMULATION_DISTANCE`, `motd`→`MOTD`,
`spawn-protection`→`SPAWN_PROTECTION`, `allow-flight`→`ALLOW_FLIGHT`, `idle-timeout`→`PLAYER_IDLE_TIMEOUT`; plus `memory`.
Nazwy zmiennych zgodne z [server properties itzg](https://docker-minecraft-server.readthedocs.io/en/latest/configuration/server-properties/).

### Komendy

Pełna pomoc: `docs/github-wiki/Komendy-blopctl.md` (sekcja `blopctl game`).

| Komenda | Działanie |
|---------|-----------|
| `game add <paczka> [--port] [--memory] [--address] [--accept-eula] [-y]` | nowy serwer dla wydanej paczki; RAM proponowany wg `memory.recommendedMb` paczki i pamięci maszyny |
| `game list` / `game status [<paczka>]` | wersja paczki, stan, gracze (`list`), TPS (`tick query`, MC ≥ 1.20.3; starsze — „—”), RAM (`docker stats`), rozmiar świata, kopie |
| `game start\|stop\|restart <paczka> [--now]` | stop/restart z odliczaniem, gdy ktoś gra; `start` także po nieudanej aktualizacji |
| `game logs <paczka> [-f] [-n N]` | logi serwera |
| `game console <paczka>` | interaktywna konsola RCON (`rcon-cli`), wyjście Ctrl+D |
| `game say <paczka> "<tekst>"` | komunikat na czacie |
| `game op\|deop <paczka> <nick>` | operatorzy (zapis w `blop.toml` + RCON) |
| `game whitelist <paczka> on\|off`, `game allow\|deny <paczka> <nick>` | whitelista |
| `game config <paczka> [<klucz> [<wartość>]] [--now]` | ustawienia gry i `memory` → przebudowa kontenera (restart jak wyżej); `""` usuwa ustawienie |
| `game update [<paczka>] [--now] [--force]` | aktualizacja bez czekania na watch (bez paczki — wszystkie) |
| `game backup <paczka> [--list]` / `game restore <paczka> [<kopia>] [-y]` | kopie świata (7 najnowszych; także w codziennym `blopctl backup`) |
| `game pregen <paczka> <promień>` | Chunky (musi być w paczce jako tylko-serwerowy; inaczej podpowiedź `pack add <id> modrinth:chunky --server-only`) |
| `game token [<wartość>]` | token raportów do huba: na maszynie z usługami wypisuje, na maszynie tylko z grą zapisuje |
| `game remove <paczka> [--purge] [-y]` | usunięcie serwera (świat zostaje, `--purge` usuwa też świat i kopie) |
| ukryte: `game watch [--quiet]`, `game report [--quiet]` | uruchamiane przez timery |

Op i whitelista przez **RCON w działającym serwerze** (`op`, `whitelist add`) — serwer rozwiązuje nick przez authlib-injector
w Drasl (sprawdzone w spike'u: działa przed pierwszym wejściem gracza). Zmienne `OPS`/`WHITELIST` z itzg rozwiązują nicki
przez zewnętrzne API (domyślnie PlayerDB, opcjonalnie Mojang — `USER_API_PROVIDER`), więc dla kont Blop się nie nadają.
Po każdym starcie `blopctl` uzgadnia listy z `blop.toml` (admin Blop zawsze op).

### Raport stanu do huba (ADR-0012 pkt 15)

`server/blopctl/src/report.rs` + `server/hub`:

| Element | Jak |
|---|---|
| Treść | `{version, state: running\|starting\|stopped\|updating\|failed, players[], maxPlayers, tps, failed, restartAt (ms), restartVersion}` |
| Kiedy | `blop-game-report.timer` co 30 s (od 0.4.0, ADR-0013), każdy przebieg `watch`, start odliczania (`updating` + `restartAt`), po aktualizacji, po nieudanym starcie |
| Ta sama maszyna co hub | `docker compose exec hub node src/cli.ts game-report <pack>` (JSON na stdin) — bez tokenu i TLS |
| Inna maszyna | `PUT https://hub.<domena>/v1/game-servers/<pack>`, `Authorization: Bearer <token>`; token = `/var/lib/blop/hub/game-token` (tworzy `blopctl` przy renderze usług, hub czyta plik przy każdym raporcie, porównanie w stałym czasie); na maszynie gry `/var/lib/blop/game/.hub-token` (0600) z `blopctl game token <TOKEN>` lub kreatora |
| Odczyt | gracze: `GET /v1/game-servers` (token Drasl; tylko liczba graczy, bez nicków — szanuje „widoczny tylko dla znajomych”); `blopctl status` na ServerA: serwery gry z innych maszyn (`cli.ts game-servers`) |
| Nieświeży raport | > 10 min bez raportu → `unknown` (bez graczy i TPS); `restartAt` tylko z przedziału (teraz − 1 min, teraz + 1 h) |
| Launcher | `social_get` dokłada `servers`; baner serwera (V-03): „Serwer zrestartuje się za N min — aktualizacja do X” albo „nie wystartował po aktualizacji” |
| Usunięcie | `game remove` na maszynie z hubem usuwa wpis; z innej maszyny wpis zostaje jako `unknown` |

### Testy

- Jednostkowe: zestaw plików serwera (side/serverFiles/overrides), podmiana plików (zmienione przez admina zostają), polityki
  configów, mapowanie Javy na tag obrazu, parsowanie `list`/`tick query`, usługi `game-*` w compose (role, aliasy Caddy,
  truststore), zgodność authlib z `server/game/compose.yaml`.
- CI (job `blopctl`, rola `both`): `pack release` → `game add` (zdrowy = authlib-injector doszedł do `auth.ci.localhost`) → `op`
  (też odrzucenie nieistniejącego gracza), `say`, `config difficulty`, kopia świata → `pack add modrinth:chunky --server-only` +
  `release` → timer instaluje nową wersję sam → Chunky w `mods/` → `pregen` → `game token`, hub zna `demo` 1.0.1 `running`.
- Wejście gracza (`server/seed/join.ts`): minimalny klient protokołu (Node, bez zależności) — logowanie Yggdrasil w Draslu,
  `session/minecraft/join`, szyfrowanie AES-CFB8, kompresja, faza konfiguracji; w CI `CiPlayer` wchodzi na `demo` (Fabric + Chunky)
  i jest w `latest.log` („joined the game”), a bez dołączenia do sesji serwer go odrzuca (`unverified_username`).
- Hub (`server/hub/test`): raport tylko z tokenem gry (token gracza odrzucony), walidacja, `restartAt`, `unknown` po 10 min.

## Wpływ na launcher

- `blop-core`: `FileEntry.side` (opcjonalne), `Manifest.server_files`, `server_overrides` — launcher pierwszych nie używa,
  drugich nie zna. Zgodność: stare launchery działają z nowymi manifestami bez zmian.
- Status serwera i „Graj → połącz” już istnieją (F-19, `server` w manifeście); adres z `game add` dociera do graczy dopiero
  po `pack release`.

## Otwarte pytania

- [x] Nieudany start po aktualizacji → serwer się wyłącza, bez cofania modów (2026-12-12, ADR-0012 pkt 14).
- [x] Raport stanu serwera gry do huba, widoczny w `blopctl status` na ServerA, ogłoszenie o restarcie z huba (2026-12-12, ADR-0012 pkt 15).
- [x] Raport: uwierzytelnienie wspólnym tokenem maszyn gry (`blopctl game token`), endpoint `PUT /v1/game-servers/<pack>` (2026-12-12).
- [ ] Usuwanie wpisu serwera z innej maszyny w hubie (dziś zostaje jako `unknown`) — np. `DELETE` z tokenem, jeśli będzie przeszkadzać.
- [x] Spike (2026-12-12, dev-stack): `op`/`whitelist add` przez RCON znajdują konto Drasl bez wcześniejszego wejścia gracza (UUID z Drasl, v4); nieistniejący nick → „That player does not exist”; `tick query` działa (1.21.4).
- [x] Obraz: przypięte wydanie itzg `2026.12.0-java{8,11,16,17,21,25}` — tag wg `manifest.java.major` (najbliższy ≥).
- [ ] Tryb `proxy` + serwer gry na tej samej maszynie: logowanie graczy idzie przez publiczny DNS i zewnętrzne proxy (brak aliasów
  w sieci Dockera). Działa na `bloppo.pl`, ale awaria zewnętrznego proxy blokuje też wejście na serwer — dodać aliasy/`extra_hosts`
  do lokalnego Caddy także w trybie proxy?
- [ ] `ENFORCE_SECURE_PROFILE=FALSE` przy domyślnym `SignPublicKeys = true` w Draslu — ustawić oba spójnie (np. włączyć wymuszanie,
  skoro Drasl podpisuje klucze) po sprawdzeniu czatu na 1.19+?
- [ ] Przypięty obraz itzg `2026.12.0` — kto i kiedy podbija wersję (np. przy nowym MC wymagającym nowszej Javy niż 25)?

## Powiązane

- [ADR-0012](../01-project/decisions/ADR-0012.md) — decyzje; [blopctl](blopctl.md) — program; [pack-builder](pack-builder.md) — `side`, `--server-only`.
- [modpack-manifest](../03-modding/modpack-manifest.md) — format manifestu; [drasl-auth-server](../02-minecraft/drasl-auth-server.md) — authlib-injector, `hasJoined`.
- [vps-server](vps-server.md), [deployment](deployment.md), [ADR-0007](../01-project/decisions/ADR-0007.md), [ADR-0011](../01-project/decisions/ADR-0011.md).
