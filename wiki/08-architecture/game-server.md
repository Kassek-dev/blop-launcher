---
id: game-server
title: Serwer gry (blopctl game)
category: architecture
status: draft
updated: 2026-12-12
depends_on: [ADR-0012, blopctl, modpack-manifest]
related: [pack-builder, vps-server, drasl-auth-server, ADR-0007, ADR-0011, deployment]
sources: []
---

# Serwer gry (blopctl game)

> **TL;DR:** `blopctl game` uruchamia serwer Minecraft na paczkę w kontenerze `itzg/minecraft-server` z authlib-injector
> (logowanie kontami Blop). Mody czyta z **tego samego podpisanego manifestu co launcher** — nowe pola `side: "client"`
> i `serverFiles[]` (zgodne wstecz) zastępują osobny `export-server`. Usługa `blop-game-watch` co 2 min sprawdza katalog
> i przy nowej wersji paczki: synchronizacja modów → kopia świata → restart od razu albo po 5 min z komunikatem na czacie.
> Działa tak samo na tej samej maszynie co usługi Blop (ServerA) i na osobnej (ServerB).

## Kontekst

[ADR-0012](../01-project/decisions/ADR-0012.md) ustala zakres (serwer na paczkę, aktualizacja przy wydaniu, kopie świata,
konsola, whitelista, ustawienia, statystyki, pre-generacja). Ta strona opisuje, jak to zbudować w [blopctl](blopctl.md),
zanim powstanie kod. Punkt wyjścia: testowy serwer z dev-stacku (`server/game/compose.yaml`, spike S-1).

## Szczegóły

### Role i przepływ

```mermaid
flowchart LR
  subgraph A[ServerA: usługi Blop]
    PB[blopctl pack release] --> CAT[packs./catalog.json + manifest\npodpisane Ed25519]
    D[Drasl auth.]
  end
  subgraph B[ServerB: serwer gry]
    W[blop-game-watch\nco 2 min] -->|nowa wersja?| CAT
    W --> S[sync modów\nsha1/sha512] --> K[kopia świata] --> R[restart\nod razu / 5 min]
    MC[itzg/minecraft-server\n+ authlib-injector] -->|hasJoined| D
  end
  L[Launcher gracza] --> CAT
  L -->|gra| MC
```

- Rola z [ADR-0011](../01-project/decisions/ADR-0011.md) pkt 14: `services`, `game` albo obie. Na jednej maszynie `blopctl` zna
  wszystko lokalnie; na ServerB kreator pyta o **domenę ServerA** i **klucz publiczny katalogu** (wklejony z `blopctl status`
  na ServerA — bez zaufania „przy pierwszym użyciu”), sprawdza katalog i zapisuje je w `blop.toml`.
- Między maszynami nie ma osobnego kanału: ServerB czyta to samo co launcher (katalog, manifest, pliki) i loguje graczy przez Drasl.

### Mody serwera: rozszerzenie manifestu (zgodne wstecz)

Obecne launchery (≤ 0.2.0) ignorują nieznane pola manifestu, ale pobrałyby każdy wpis z `files[]`. Dlatego:

| Rodzaj moda | Gdzie w manifeście | Launcher | Serwer |
|-------------|--------------------|----------|--------|
| obie strony (domyślnie) | `files[]` | pobiera | pobiera |
| tylko klient (minimapy, shadery, menu) | `files[]` + `"side": "client"` | pobiera (stare też) | **pomija** |
| tylko serwer (Chunky, mody admina) | **`serverFiles[]`** (ten sam format wpisu) | nie widzi (stare też) | pobiera |
| configi | `overrides[]` (jak dziś) | wg `policy` | tylko ścieżki `config/`, `defaultconfigs/` |
| configi tylko serwera | **`serverOverrides[]`** (z folderu `server-overrides/` paczki) | nie widzi | zawsze nadpisuje |

- `schemaVersion` zostaje 1 (pola opcjonalne); `schemas/manifest.schema.json` + `blop-core` dostają `side`, `serverFiles`,
  `serverOverrides`; nowy launcher pomija wpisy `side: "server"` dla porządku, choć tam ich nie będzie.
- pack-builder (**zrobione**, 2026-12-12): strona z Modrinth w `pack.lock.json` (`client_side = unsupported` → `server`,
  `server_side = unsupported` → `client`, paczki zasobów/shadery → `client`), `side = "client" | "server" | "both"` w `pack.toml`
  ją nadpisuje; `pack add … --server-only` / `--client-only`; stare lockfile — strona dociągana przy `release`, więc istniejące
  paczki (np. bloppo.pl) dostaną `side: "client"` przy Sodium itd. przy najbliższym wydaniu, bez zmian w `pack.toml`.
- `blop-core` (**zrobione**): `Side`, `FileEntry.side`, `Manifest.server_files`/`server_overrides`, `player_files()` (launcher)
  i `game_server_files()` (blopctl); nieznana wartość `side` = obie strony.
- Loader: `TYPE=FABRIC|NEOFORGE` + `FABRIC_LOADER_VERSION|NEOFORGE_VERSION` i `VERSION` z manifestu; obraz Javy wg
  `manifest.java.major` albo wersji MC (≤1.16 → `java8`, 1.17–1.20.4 → `java17`, 1.20.5+ → `java21`, nowsze — wg manifestu);
  tag obrazu przypięty do wydania itzg (nie pływające `java21`).

### Synchronizacja i aktualizacja

`blopctl` sam układa `/var/lib/blop/game/<paczka>/data/mods` (nie mechanizmy pobierania z itzg) — te same sumy kontrolne
co launcher, ten sam podpis katalogu:

1. **Watch** (`blop-game-watch.timer`, co 2 min; na maszynie z usługami też od razu po `pack release`): katalog → podpis →
   wersja paczki ≠ zainstalowana (`game/<paczka>/state.json`: wersja, sha256 manifestu, lista plików zarządzanych)?
2. **Przygotowanie bez przerwy w grze**: pobranie nowych plików do `game/<paczka>/staging/` z weryfikacją sha1/sha512.
3. **Czekanie na graczy**: RCON `list` (`docker compose exec game-<paczka> rcon-cli`, port RCON nie jest wystawiany).
   Pusto → od razu. Ktoś gra → `say` z odliczaniem (5 min, 1 min, 30 s, 10 s) i ogłoszenie w launcherze (patrz otwarte pytania).
4. **Kopia świata**: `save-off` + `save-all flush` → tar świata do `/var/backups/blop/game/<paczka>/` → `save-on`.
5. **Podmiana**: stop kontenera → usunięcie plików zarządzanych spoza nowej listy (pliki dodane ręcznie przez admina zostają,
   z ostrzeżeniem) → przeniesienie ze `staging/` → configi → nowe `env` (loader/MC) → start.
6. **Sprawdzenie**: zdrowie kontenera (`mc-health` z itzg) w limicie (domyślnie 10 min dla dużych paczek), potem `state.json`.
   Nieudany start → **serwer zostaje wyłączony** (bez cofania modów; ADR-0012 pkt 14), w `state.json` wersja oznaczona
   `failed` — watch nie ponawia jej, dopóki admin nie uruchomi serwera (`game start`) albo nie wyjdzie nowsza wersja paczki;
   raport `failed` do huba.

Ręcznie: `blopctl game update <paczka> [--now]`, `game status` pokazuje „czeka na restart (gracze: 3, za 4 min)”.

### Kontener i porty

- Usługa `game-<paczka>` w generowanym `compose.yaml` (ta sama maszyna) albo jedynej konfiguracji roli `game`;
  wspólna usługa `authlib` (jak w dev-stacku, suma pinowana).
- Porty: 25565, 25566, … (`game add` wybiera wolny, można podać `--port`); wystawiony tylko port gry.
- authlib-injector: zawsze `https://auth.<domena>/authlib-injector` — **spike 2026-12-12**: adres wewnętrzny
  (`http://drasl:25585/…`) nic nie daje, Drasl przekierowuje authlib-injector na swój publiczny BaseURL. Na tej samej maszynie
  (tryb direct) Caddy ma w sieci Dockera aliasy `auth.<domena>`/`packs.<domena>`, więc kontener gry trafia do niego bez pętli
  przez publiczny adres; domeny próbne `*.localhost` dostają truststore z lokalnym CA Caddy (usługa `truststore`, jak dev-stack).
  `ONLINE_MODE=TRUE`, `ENFORCE_SECURE_PROFILE=FALSE`; obraz `itzg/minecraft-server:2026.12.0-java{8,11,16,17,21,25}`.
- Adres w katalogu (`server` w `pack.toml` → manifest): `game add` ustawia go sam, gdy usługi są na tej maszynie
  (`--address mc.bloppo.pl` albo domyślnie `<domena>:<port>`); na ServerB wypisuje komendę do wykonania na ServerA
  (`blopctl pack set-server <paczka> <adres>`), bo źródła paczek są tylko tam.
- `blop.toml`:

```toml
[[game]]
pack = "survival"
port = 25565
memory = "6G"
address = "mc.bloppo.pl:25565"
whitelist = false
allow = []                 # gdy whitelist = true
ops = ["Kassek"]           # admin Blop dodawany zawsze
[game.properties]          # whitelista kluczy → zmienne itzg (DIFFICULTY, MODE, SEED, MAX_PLAYERS, VIEW_DISTANCE, MOTD, PVP …)
difficulty = "normal"
```

### Komendy

| Komenda | Działanie |
|---------|-----------|
| `game add <paczka> [--port] [--memory] [--address]` | nowy serwer; RAM proponowany: wolna pamięć vs `memory.recommendedMb` paczki + zapas, ostrzeżenie przy przekroczeniu sumy |
| `game list` / `game status [<paczka>]` | wersja paczki, stan, gracze (`list`), TPS (`tick query`, MC ≥ 1.20.3; starsze — „—”), RAM (`docker stats`), rozmiar świata, ostatnia kopia |
| `game start\|stop\|restart <paczka>` | restart też z odliczaniem, gdy ktoś gra (`--now` pomija) |
| `game logs <paczka> [-f]` | logi serwera |
| `game console <paczka>` | interaktywna konsola RCON (`rcon-cli`) |
| `game say <paczka> "<tekst>"` | komunikat na czacie |
| `game op\|deop <paczka> <nick>` | operatorzy (zapis w `blop.toml` + RCON) |
| `game whitelist <paczka> on\|off`, `game allow\|deny <paczka> <nick>` | whitelista |
| `game config <paczka> [<klucz> [<wartość>]]` | ustawienia gry i `memory` → przebudowa kontenera (restart jak wyżej) |
| `game update <paczka> [--now]` | aktualizacja bez czekania na watch |
| `game backup <paczka> [--list]` / `game restore <paczka> [<kopia>]` | kopie świata (7 najnowszych w `/var/backups/blop/game/<paczka>/`; codziennie z `blopctl backup`/timerem) |
| `game pregen <paczka> <promień>` | Chunky (musi być w paczce jako tylko-serwerowy; inaczej podpowiedź `pack add … modrinth:chunky --server-only`) |
| `game remove <paczka> [--purge]` | usunięcie serwera (świat zostaje, `--purge` usuwa też świat i kopie) |

Op i whitelista przez **RCON w działającym serwerze** (`op`, `whitelist add`) — serwer rozwiązuje nick przez authlib-injector
w Drasl (sprawdzone w spike'u: działa przed pierwszym wejściem gracza); zmienne `OPS`/`WHITELIST` z itzg pytają API Mojanga, więc dla kont Blop się nie nadają.
Po każdym starcie `blopctl` uzgadnia listy z `blop.toml`.

### Stan implementacji (2026-12-12)

Zrobione w `server/blopctl/src/game.rs` (+ `config.rs`, `render.rs`, `service.rs`, `setup.rs`, `doctor.rs`, `main.rs`):
rola `game` (kreator: „usługi”, „usługi + serwer gry”, „tylko serwer gry” z kluczem katalogu sprawdzanym od razu), wszystkie
komendy z tabeli, `blop-game-watch.timer` (co 2 min, po `pack release` na tej maszynie od razu przez `systemctl start --no-block`),
blokada `game/.lock` (watch nie wchodzi w ręczną aktualizację), anty-rollback numeru katalogu, kopie świata w codziennym
`blopctl backup`, `status`/`doctor` wg ról (na maszynie tylko z grą: katalog + podpis + `auth.…/authlib-injector`),
`status` pokazuje klucz katalogu. pack-builder: `set-server <id> <host[:port]>` (używa go `game add`).
Krok 4 (2026-12-12) — raport stanu do huba (ADR-0012 pkt 15), `server/blopctl/src/report.rs` + `server/hub`:

| Element | Jak |
|---|---|
| Treść | `{version, state: running\|starting\|stopped\|updating\|failed, players[], maxPlayers, tps, failed, restartAt (ms), restartVersion}` |
| Kiedy | `blop-game-report.timer` co 30 s (od 0.4.0, ADR-0013), każdy przebieg `watch` (co 2 min), start odliczania (`updating` + `restartAt = teraz + 5 min`, tylko gdy ktoś gra), po aktualizacji, po nieudanym starcie |
| Ta sama maszyna co hub | `docker compose exec hub node src/cli.ts game-report <pack>` (JSON na stdin) — bez tokenu i TLS |
| Inna maszyna | `PUT https://hub.<domena>/v1/game-servers/<pack>`, `Authorization: Bearer <token>`; token = `<lib>/hub/game-token` (32 B losowe, hex, tworzy `blopctl` przy renderze usług, hub czyta plik przy każdym raporcie, porównanie w stałym czasie); na maszynie gry `<lib>/game/.hub-token` (0600) z `blopctl game token <TOKEN>` lub kreatora |
| Odczyt | gracze: `GET /v1/game-servers` (token Drasl; tylko liczba graczy, bez nicków — szanuje „widoczny tylko dla znajomych”); `blopctl status` na ServerA: sekcja „Serwery gry na innych maszynach” (`cli.ts game-servers`) |
| Nieświeży raport | > 10 min bez raportu → `unknown` (bez graczy i TPS); `restartAt` tylko z przedziału (teraz − 1 min, teraz + 1 h) |
| Launcher | `social_get` dokłada `servers`; baner serwera (V-03): „Serwer zrestartuje się za N min — aktualizacja do X” albo „nie wystartował po aktualizacji” |
| Usunięcie | `game remove` na maszynie z hubem usuwa wpis; z innej maszyny wpis zostaje jako `unknown` |

### Testy

- Jednostkowe: wybór zestawu plików (side/serverFiles/overrides), mapowanie Javy, generowanie usług `game-*`, plan synchronizacji.
- Jednostkowe (zrobione): zestaw plików serwera, podmiana plików (zmienione przez admina zostają), polityki configów,
  parsowanie `list`/`tick query`, usługi `game-*` w compose (role, aliasy Caddy, truststore), zgodność authlib z `server/game/compose.yaml`.
- CI (job `blopctl`, rola `both`): `pack release` → `game add` (zdrowy = authlib-injector doszedł do `auth.ci.localhost`) → `op`
  (też odrzucenie nieistniejącego gracza), `say`, `config difficulty`, kopia świata → `pack add modrinth:chunky --server-only` +
  `release` → timer instaluje nową wersję sam → Chunky w `mods/` → `pregen` → `game token`, hub zna `demo` 1.0.1 `running`.
- Wejście gracza (krok 5, `server/seed/join.ts`): minimalny klient protokołu (Node, bez zależności) — logowanie Yggdrasil
  w Draslu, `session/minecraft/join`, szyfrowanie AES-CFB8, kompresja, faza konfiguracji, stan gry; w CI `CiPlayer` wchodzi
  na `demo` (Fabric + Chunky) i jest w `latest.log` („joined the game”), a bez dołączenia do sesji serwer go odrzuca
  (`unverified_username`). Sprawdzone też lokalnie na serwerze z `./dev.sh game`.
- Hub (`server/hub/test`): raport tylko z tokenem gry (token gracza odrzucony), walidacja, `restartAt`, `unknown` po 10 min.

## Wpływ na launcher

- `blop-core`: `FileEntry.side` (opcjonalne), `Manifest.server_files`, `server_overrides` — launcher pierwszych nie używa,
  drugich nie zna. Zgodność: stare launchery działają z nowymi manifestami bez zmian.
- Status serwera i „Graj → połącz” już istnieją (F-19, `server` w manifeście).

## Otwarte pytania

- [x] Nieudany start po aktualizacji → serwer się wyłącza, bez cofania modów (2026-12-12, ADR-0012 pkt 14).
- [x] Raport stanu serwera gry do huba, widoczny w `blopctl status` na ServerA, ogłoszenie o restarcie z huba (2026-12-12, ADR-0012 pkt 15).
- [x] Raport: uwierzytelnienie wspólnym tokenem maszyn gry (`blopctl game token`), endpoint `PUT /v1/game-servers/<pack>` (2026-12-12).
- [ ] Usuwanie wpisu serwera z innej maszyny w hubie (dziś zostaje jako `unknown`) — np. `DELETE` z tokenem, jeśli będzie przeszkadzać.
- [x] Spike (2026-12-12, dev-stack): `op`/`whitelist add` przez RCON znajdują konto Drasl bez wcześniejszego wejścia gracza (UUID z Drasl, v4); nieistniejący nick → „That player does not exist”; `tick query` działa (1.21.4).
- [x] Obraz: przypięte wydanie itzg `2026.12.0-java{8,11,16,17,21,25}` — tag wg `manifest.java.major` (najbliższy ≥).

## Powiązane

- [ADR-0012](../01-project/decisions/ADR-0012.md) — decyzje; [blopctl](blopctl.md) — program; [pack-builder](pack-builder.md) — `side`, `--server-only`.
- [modpack-manifest](../03-modding/modpack-manifest.md) — format manifestu; [drasl-auth-server](../02-minecraft/drasl-auth-server.md) — authlib-injector, `hasJoined`.
- [vps-server](vps-server.md), [deployment](deployment.md), [ADR-0007](../01-project/decisions/ADR-0007.md), [ADR-0011](../01-project/decisions/ADR-0011.md).
