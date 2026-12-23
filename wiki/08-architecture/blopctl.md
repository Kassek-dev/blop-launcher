---
id: blopctl
title: blopctl — instalator i program zarządzania serwerem
category: architecture
status: verified
updated: 2026-12-23
depends_on: [ADR-0011, vps-server, deployment]
related: [ADR-0020, pack-builder, server-setup-guide, game-server, ci-release, drasl-auth-server, ADR-0009, ADR-0010, ADR-0017, app-structure]
sources: [server/blopctl/src/main.rs, server/blopctl/src/config.rs, server/blopctl/src/render.rs, server/blopctl/src/setup.rs, server/blopctl/src/paths.rs, server/blopctl/src/service.rs, server/install.sh, docs/github-wiki/Komendy-blopctl.md, https://github.com/unmojang/drasl/blob/v4.0.2/main.go, https://github.com/unmojang/drasl/blob/v4.0.2/api.go, https://github.com/unmojang/drasl/blob/v4.0.2/doc/configuration.md, https://github.com/unmojang/drasl/blob/v4.0.2/doc/usage.md, https://caddyserver.com/docs/automatic-https]
---

# blopctl — instalator i program zarządzania serwerem

> **TL;DR:** `blopctl` to jedna binarka w Rust (crate `server/blopctl`, wersja = wersja projektu, obecnie **0.7.0**), która
> instaluje i obsługuje serwer Blop: kreator `setup`, usługi w Dockerze z generowanym compose, `blop.service` i timery systemd,
> konfiguracja `/etc/blop/blop.toml`, dane `/var/lib/blop/`. Historia: 0.2.0 — zastępuje `prod.sh` (instalacja, status, doctor,
> update, zaproszenia, gracze, kopie); 0.3.0 — serwery gry (`game`, [game-server](game-server.md)); 0.5.0 — `pack`/`announce`
> natywnie w Rust (zamiast obrazu pack-buildera), `cape`/`skin`, `pack icon|banner`; 0.7.0 — `pack proposals|import` (F-31,
> [ADR-0017](../01-project/decisions/ADR-0017.md)). Pełna, generowana lista komend: `docs/github-wiki/Komendy-blopctl.md`.

## Kontekst

[ADR-0011](../01-project/decisions/ADR-0011.md) zastępuje ręczne wdrożenie ([server-setup-guide](server-setup-guide.md),
`prod.sh`) instalatorem i programem zarządzania. Strona powstała jako projekt przed kodem; od 2026-12-14 opisuje **stan kodu**
(`server/blopctl/src/`, sprawdzony z pomocą programu). Produkcja `bloppo.pl` działa na `blopctl` od 2026-12-13 (TODO.md).

## Szczegóły

### Wersje i wydania

**Jedna wersja dla całego projektu** (decyzja właściciela 2026-12-12, ADR-0011 pkt 16):
tag `vX.Y.Z` buduje launcher **i** artefakty serwera w tym samym wydaniu GitHub.
- `releases/latest/download/install.sh` zawsze działa (przy osobnych tagach `server-v*` „latest” mogłoby wskazywać wydanie bez serwera).
- `blopctl` i launcher z tej samej wersji na pewno mówią tym samym kontraktem (schematy, katalog).
- Koszt: wydanie zmieniające tylko serwer pokaże graczom aktualizację launchera bez zmian — dopuszczalne przy tej skali;
  w opisie wydania sekcje „Launcher” / „Serwer”.

Artefakty serwera w wydaniu:

| Plik | Zawartość |
|------|-----------|
| `install.sh` | mały skrypt POSIX sh (bez wersji w nazwie) |
| `blopctl-x86_64-linux`, `blopctl-aarch64-linux` | statyczne binarki (musl) |
| `SHA256SUMS`, `SHA256SUMS.sig` | sumy + podpis Ed25519 kluczem wydań serwera (osobny od klucza katalogu i updatera) |
| obraz `ghcr.io/kassek-dev/blop-hub:X.Y.Z` | multi-arch (amd64, arm64); `blop-pack-builder` tylko do 0.4.x |

Obrazy obce są przypięte **po tagu** w `render.rs` (nie po digest — wcześniejszy plan „po digest” nie został wdrożony):
`caddy:2.11`, `unmojang/drasl:4.0.2`, `itzg/minecraft-server:2026.12.0-java{8,11,16,17,21,25}`, `curlimages/curl:8.17.0`
(pobranie authlib-injector). Test pilnuje, by tagi Caddy i Drasla były takie same jak w `server/compose.yaml`.

### Instalacja

```bash
curl -fsSL https://github.com/Kassek-dev/blop-launcher/releases/latest/download/install.sh | sudo sh
```

`install.sh`:
1. Sprawdza: root, Linux, architektura (`uname -m`: x86_64 / aarch64), `curl` lub `wget`.
2. Pobiera `blopctl-<arch>`, `SHA256SUMS`, `SHA256SUMS.sig` z tego samego wydania (`--version X.Y.Z` / `BLOP_VERSION` — inne
   wydanie; `BLOP_BASE_URL` — folder z plikami w testach).
3. Weryfikuje sumę (`sha256sum`); podpis sprawdza **sam `blopctl`** (`blopctl self-verify SUMS SIG`, ukryta komenda, klucz publiczny
   wkompilowany) — w sh nie ma Ed25519. Kolejność: suma → `self-verify` → instalacja do `/usr/local/bin/blopctl`
   (`BLOP_INSTALL_DIR`).
4. Uruchamia `blopctl setup` (z `</dev/tty`, żeby kreator działał mimo `curl | sh`); flagi po `sh -s --` przechodzą do `setup`,
   `--no-setup` kończy na instalacji programu.

### Kreator `blopctl setup`

Pytania (wszystkie też jako flagi — `docs/github-wiki/Komendy-blopctl.md`; `--yes` przyjmuje flagi i wartości domyślne):

| # | Pytanie | Uwagi |
|---|---------|-------|
| 1 | Rola maszyny: `services` / `both` (usługi + serwery gry) / `game` (tylko serwery gry) | `--role`; rola `game` pyta dalej o domenę maszyny z usługami, admina, klucz katalogu (`--catalog-key`, z `blopctl status`) i token raportów (`--hub-token`, z `blopctl game token`) |
| 2 | Domena (np. `bloppo.pl`) | `auth.`, `packs.`, `hub.` muszą wskazywać na tę maszynę; DNS (i rekordy w proxy Cloudflare) sprawdza `doctor` uruchamiany na końcu kreatora |
| 3 | Nick admina | konto Drasla z `DefaultAdmins` |
| 4 | Hasło admina | `--password-file` / `BLOP_ADMIN_PASSWORD`; kreator sam rejestruje konto przez API (kod zaproszenia z pierwszego startu Drasla) i zapisuje token API — bez kroku w przeglądarce |
| 5 | Porty 80/443 | wykrywa, czy są zajęte i przez jaki program; zajęte → tryb `proxy` (`--mode proxy`, `--listen`, domyślnie `127.0.0.1:8480`) + gotowy fragment konfiguracji do wklejenia; inaczej błąd „zwolnij porty” |
| 6 | Kopie zapasowe: codziennie? ile trzymać (14)? kopia poza serwer (rsync/rclone, opcjonalnie) | `--no-daily-backup`, `--keep`, `--remote`; timer systemd |

Klucz podpisu katalogu **nie jest pytaniem**: kreator tworzy go sam (`pack keygen`), jeśli go nie ma; przy `--restore` zostaje
klucz z kopii. Potem: instalacja Dockera, jeśli go brak (po potwierdzeniu — **oficjalny skrypt `get.docker.com`**), zapis
konfiguracji, jednostki systemd, pobranie obrazów, start, konto admina, `doctor`, podsumowanie (adresy, klucz publiczny do
`BLOP_CATALOG_PUBKEYS`, link zaproszenia).

Przywracanie (archiwum sprawdzane przed rozpakowaniem: tylko pliki i foldery w znanych katalogach — bez dowiązań, ścieżek bezwzględnych
i `..`; z ustawień kopii przechodzą domena, admin, sieć i liczba kopii — obrazy nigdy, `backup.remote` tylko po potwierdzeniu albo
z `--remote`): `blopctl setup --restore <kopia.tar.gz>` — ten sam kreator, ale dane, klucze i logowanie admina z kopii
(przeprowadzka `bloppo.pl` 2026-12-13; format kopii z `prod.sh backup` też wczytywany — ustawienia z jej `env.backup`).

### Układ plików

| Ścieżka | Zawartość | Prawa |
|---------|-----------|-------|
| `/usr/local/bin/blopctl` (+ `blopctl.old` po `update`) | program | 0755 root |
| `/etc/blop/blop.toml` | konfiguracja (poniżej) | 0644 root |
| `/etc/blop/admin.token` | token API konta admina w Drasl (`setup`, `blopctl admin login`) | 0600 root |
| `/var/lib/blop/compose.yaml`, `Caddyfile`, `drasl/config.toml` | **generowane** przez `blopctl` (nagłówek „nie edytuj”) | 0644 |
| `/var/lib/blop/{drasl/state,hub,packs-src,public}/` | dane usług (`packs-src/<id>/pack.toml`, `overrides/`, `announcements.json`) — nazwy jak `server/data/` z `prod.sh`, więc jego kopie przywracają się bez zmian | `hub`, `packs-src`, `public`, `secrets`: uid 1000 (użytkownik `node` w obrazie huba) |
| `/var/lib/blop/caddy/{data,config}` | certyfikaty i stan Caddy (bind mount, nie wolumen Dockera) | |
| `/var/lib/blop/hub/renames/` | zlecenia zmiany nicku od huba (F-66): `<id>.json` z tokenem gracza, 0600; `blop-agent` sprawdza je co 2 s ([ADR-0022](../01-project/decisions/ADR-0022.md)) | 0700, uid 1000 |
| `/var/lib/blop/secrets/` | `catalog-signing.key` (+ `.pub`) — tutaj, nie w `/etc`, bo pisze je `blopctl pack` jako uid 1000 | 0700, uid 1000 |
| `/var/lib/blop/hub/game-token` | token raportów serwerów gry (tworzy `blopctl` przy renderze usług) | |
| `/var/lib/blop/game/<paczka>/{data,state.json,staging}`, `game/.authlib`, `game/.trust`, `game/.hub-token`, `game/.lock` | serwery gry ([game-server](game-server.md)) | `.hub-token` 0600 |
| `/var/lib/blop/.update-check.json` | wynik ostatniego sprawdzenia nowej wersji (dla `status`) | |
| `/var/backups/blop/` | kopie `blop-<data>.tar.gz`; `game/<paczka>/` — kopie światów | 0700 root |
| `/etc/systemd/system/blop.service`, `blop-backup.{service,timer}`, `blop-game-watch.{service,timer}`, `blop-game-report.{service,timer}` | jednostki (timery gry tylko przy roli `game`) | |
| `/usr/share/bash-completion/completions/blopctl`, `/usr/local/share/zsh/site-functions/_blopctl`, `/usr/share/fish/vendor_completions.d/blopctl.fish`, `/usr/local/share/man/man1/blopctl.1` | podpowiadanie, man (`setup` zapisuje) | |

Timery: `blop-backup.timer` — codziennie `04:00` + losowo do 30 min, `Persistent=true`; `blop-game-watch.timer` — 2 min po
starcie i 2 min po zakończeniu poprzedniego przebiegu; `blop-game-report.timer` — co 30 s (`service.rs`).

`blop.toml` (`config.rs`, `deny_unknown_fields`):

```toml
version = 1
role = ["services"]            # services, game (obie = "both" w kreatorze)
domain = "bloppo.pl"
admin = "blopadmin"
# catalog_key = "…"            # tylko rola game bez usług: klucz publiczny katalogu z maszyny z usługami

[network]
mode = "direct"                # direct (80/443) | proxy
listen = "127.0.0.1:8480"      # tylko mode = "proxy"; walidacja: wyłącznie adres loopback (proxy musi stać na tej maszynie)
api = "127.0.0.1:25585"        # port Drasla wystawiony dla samego blopctl (API admina), tylko loopback

[backup]
daily = true
keep = 14
remote = ""                    # np. "rclone:b2:blop" albo "rsync:user@host:/backups/blop"

[updates]
check = true                   # status pokazuje nową wersję; bez automatycznych aktualizacji

# [images] hub = "blop-hub:dev"   # tylko próby z lokalnym obrazem; dawne images.pack_builder jest czytane i pomijane

# [[game]] …                   # serwery gry — game-server.md
```

`blopctl config get|set <klucz> [wartość]`: klucze `role`, `network.mode`, `network.listen`, `network.api`, `backup.daily`,
`backup.keep`, `backup.remote`, `updates.check`, `images.hub` (`domain`/`admin` tylko odczyt — zmiana przez przeprowadzkę);
`set` regeneruje pliki i restartuje usługi.

### Komendy (stan 0.7.0)

Pełna pomoc każdej komendy: `docs/github-wiki/Komendy-blopctl.md` (generowana z `blopctl --help` przez `tools/gh_wiki.py gen`).

| Komenda | Działanie |
|---------|-----------|
| `setup [--role …] [--domain …] [--admin …] [--mode direct\|proxy] [--restore PLIK] [--yes]` | kreator (wyżej) |
| `status` | usługi, adresy, liczba kont i paczek, klucz katalogu, ostatnia kopia, „dostępna X.Y.Z”, serwery gry (też z innych maszyn — z huba) |
| `start` / `stop` / `restart [caddy\|drasl\|hub]` | przez `systemctl` (`blop.service` uruchamia `docker compose up`) |
| `logs [caddy\|drasl\|hub] [-f] [-n N]` | logi kontenerów |
| `doctor` | Docker i kontenery, DNS (IP vs adres publiczny z api.ipify.org, zakresy Cloudflare), w trybie proxy lokalny port, HTTPS `auth.`/`hub.`, katalog + **podpis kluczem serwera**, dysk, wiek kopii i timer, kopia poza serwer, prawa `secrets/`, token admina, nowa wersja; kod wyjścia 1 przy błędach |
| `update [--check] [--to X.Y.Z] [--rollback] [-y]` | lista zmian z GitHuba → kopia → nowa binarka (podpis + suma, stara jako `blopctl.old`) → `config apply --pull` nową wersją → `doctor`; błąd = powrót do starej binarki |
| `invite create [--count N]` / `invite list` / `invite revoke <kod>` | zaproszenia przez API Drasla (link `blop://invite/<kod>` + strona www) |
| `user list` / `ban` / `unban` / `password` / `delete <nick>` | konta (API Drasla; konto admina chronione przed ban/delete) |
| `admin login` | zapisuje token API admina (zgubiony token, po przywróceniu cudzej kopii); Drasl zwraca ten sam token |
| `admin rotate-token` | unieważnia token API admina i zapisuje nowy (po wycieku hasła lub tokenu, 1.0.3) |
| `backup [--quiet]` / `backup list` / `restore <plik>` | kopie (spójne: zatrzymanie Drasla i huba na czas kopii, jak `prod.sh backup`; światy gry w osobnych kopiach; `backup.remote` → rsync/rclone); przywraca też kopie z `prod.sh` |
| `pack list\|init\|add\|remove\|set-server\|update\|release\|verify\|keygen\|icon\|banner` | paczki — od 0.5.0 natywnie w Rust (`src/pack/`), [pack-builder](pack-builder.md); jako root `blopctl` uruchamia sam siebie jako uid 1000 (`BLOPCTL_PACK_ENV`) |
| `pack proposals [--remove N]` / `pack import <nr> <id>` | (0.7.0, F-31, ADR-0017) propozycje paczek od graczy z huba (`node src/cli.ts proposals\|proposal\|proposal-remove` w kontenerze huba); `import` tworzy `packs-src/<id>` z modami przypiętymi do wersji gracza i configami w `overrides/config` — szczegóły w [pack-builder](pack-builder.md) |
| `announce add\|list\|remove` | ogłoszenia w launcherze (F-34), ponowny podpis katalogu |
| `cape add <id> <plik.png> [--name …]` / `cape list` / `cape remove <id>`; `skin add … [--slim]` / `skin list` / `skin remove` | (0.5.0, F-22, [ADR-0014](../01-project/decisions/ADR-0014.md)) galeria: peleryna PNG 64×32, skin PNG 64×64 (lub stary 64×32), do 64 KB; `public/{capes,skins}/<id>.png` + `index.json` (id, nazwa, sha256, `slim`), zapis jako uid 1000 |
| `game …` | serwery gry (0.3.0) — [game-server](game-server.md) |
| `reports [N]` / `report <KOD>` | zgłoszenia awarii (CLI huba) |
| `config show\|get\|set\|apply [--pull]` | wyżej |
| `uninstall [--purge] [-y]`, `completions <bash\|zsh\|fish>`, `--version` | |
| ukryte: `self-verify`, `man`, `game watch`, `game report` | dla `install.sh`, `setup` i timerów systemd |

Od 0.8.0 ([ADR-0018](../01-project/decisions/ADR-0018.md)):
- `pack import-mrpack <plik.mrpack|slug[@wersja]> <id>` — paczka serwera z modpacka Modrinth (`src/pack/mrpack.rs`):
  pliki z Modrinth (sha1 → projekt) trafiają do `pack.toml` przypięte do wersji, `env` modpacka → `side`/`optional`,
  `overrides/` i `server-overrides/` bez jarów → `overrides/`; pliki spoza Modrinth pominięte z listą. Plik czyta root
  i podaje procesowi użytkownika aplikacji na stdin (limit 512 MiB).
- `pack proposal <nr>` — szczegóły propozycji gracza (mody, „wymagane przez”, lista plików configów).
- `pack release <id> --dry-run` — podgląd: rozwiązanie wersji, różnice względem opublikowanego manifestu (mody i
  overrides), NOTES; nic nie zapisuje.
- `status` — sekcja „Gracze” z `stats` CLI huba (konta, aktywni, propozycje, udostępnienia, miejsce); starszy hub
  bez `stats` jest pomijany.

Panel www — 0.9.0 (F-48): zakres [ADR-0019](../01-project/decisions/ADR-0019.md), architektura
[ADR-0020](../01-project/decisions/ADR-0020.md) (`blop-panel` bez roota + `blop-agent`, `panel enable`, TOTP).

### Budowa programu

- Crate **`server/blopctl`** (edition 2024, `rust-version = 1.92`) — osobny workspace i `Cargo.lock`, zależność ścieżką od
  `blop-core` z `default-features = false` (bez `keyring`; podpisy, typy katalogu i manifestu, `share` dla propozycji).
- Biblioteki: `clap` (+ `clap_complete`, `clap_mangen`), `inquire`, `toml`, `serde_json`, `reqwest` (blocking, rustls + ring),
  `ed25519-dalek`, `sha2`, `tar` + `flate2` (kopie), `jsonschema` (walidacja manifestu i katalogu, schematy wbudowane).
  Docker przez CLI `docker compose` (bez API demona w Rust — prościej, te same komunikaty błędów).
- Komunikaty i pomoc **tylko po polsku** (administratorzy to właściciel i znajomi).
- `BLOP_ROOT` (wszystkie ścieżki pod wskazanym folderem, bez systemd i bez roota) + `BLOP_PROJECT` (nazwa projektu compose,
  domyślnie `blop`) — próby lokalne obok dev-stacku; ukryte flagi `setup --hub-image/--no-pull` dla obrazów zbudowanych lokalnie
  (`--pack-builder-image` od 0.5.0 ignorowana).
- `Caddyfile` i szablon `config.toml` Drasla są wkompilowane (`include_str!`) **z tych samych plików co dev-stack**
  (`server/caddy/Caddyfile`, `server/drasl/config.toml.tmpl`); `compose.yaml` jest składany w kodzie (`render.rs`), a test
  porównuje obrazy z `server/compose.yaml` i authlib-injector z `server/game/compose.yaml`.

### Testy i CI

- Jednostkowe: generowanie compose/Caddyfile/Drasla dla obu trybów sieci i ról, parsowanie `blop.toml`, kopie (odrzucanie
  spreparowanych archiwów), `pack` (glob, wersje, edycje `pack.toml`, zgodność z przykładami w `schemas/examples/`), propozycje.
- CI job `blopctl`: fmt, clippy, testy, `tools/gh_wiki.py gen --check`; potem na runnerze **jako root z systemd i Dockerem**:
  jednorazowy klucz wydań → `install.sh` z lokalnych plików (`BLOP_BASE_URL=file://…`) → `setup --yes` (`ci.localhost`) → status,
  zaproszenie, rejestracja gracza, ban (logowanie 403) / unban, ochrona admina, `pack`, galerie, `config set`, HTTPS przez Caddy,
  serwer gry ([game-server](game-server.md)) → `backup` → `uninstall --purge` → `setup --restore`. `rehearsal.sh` zostaje,
  dopóki istnieje `prod.sh`.
- Wydanie (`release.yml`): `blopctl` statycznie (musl) na x86_64 i aarch64 (natywny runner `ubuntu-24.04-arm`) z kluczem
  `BLOPCTL_RELEASE_PUBKEY`; obraz `blop-hub` (amd64 + arm64) do GHCR (do 0.4.x także `blop-pack-builder`); `SHA256SUMS`
  podpisany sekretem `BLOPCTL_SIGNING_KEY` (`tools/release_sign.mjs`), `install.sh` — do szkicu wydania.

### Stan implementacji

- 0.2.0 (2026-12-12): wszystkie komendy usług, `install.sh`, `tools/release_sign.mjs`, joby CI i wydania; sprawdzone lokalnie
  (piaskownica `BLOP_ROOT`, tryb proxy) i po wydaniu (sumy, `self-verify`, statyczne binarki, obrazy GHCR pobierane anonimowo).
  Klucz wydań u właściciela: `~/.tauri/blopctl-release.key`.
- 0.3.0–0.4.x: serwery gry, raporty do huba ([game-server](game-server.md)).
- 0.5.0: `pack`/`announce` w Rust, galerie, ikony/banery paczek, loader Forge w `pack` i `game`.
- 0.7.0 (2026-12-14): `pack proposals|import`; testy `blopctl` 41/41 (CHANGES.md).
- Produkcja (TODO.md, 2026-12-14): `bloppo.pl` na `blopctl`, rola `both`, tryb `proxy` (`127.0.0.1:8480`) za systemowym Caddy,
  VPS aarch64; hub 0.4.0 — aktualizacja do 0.7.0 (`sudo blopctl update`) czeka na właściciela.

## Wpływ na launcher

Brak zmian w kontrakcie (katalog, manifesty, hub). Po stronie launchera: wspólna wersja wydań i sekcja „Serwer” w opisach
wydań; `blop-core` ma feature `client` (domyślny: `keyring`, moduł `auth::store`), `blopctl` buduje go bez niego.
Nowe funkcje launchera korzystające z nowych tras huba (np. udostępnianie i propozycje w 0.7.0) działają dopiero po
`blopctl update` na serwerze — launcher musi łagodnie obsłużyć brak trasy (404) na starszym hubie.

## Otwarte pytania

- [x] Jedna wersja dla launchera i serwera (tag `vX.Y.Z`) zamiast `server-v*` → **tak** (2026-12-12).
- [x] Rejestracja admina przez API → **działa** (spike na czystym Drasl 4.0.2, 2026-12-12): pierwszy start loguje `No users found! Here's an invite URL: …?invite=<kod>` (zgodne z `doc/usage.md`: przy `RequireInvite` Drasl wypisuje pierwsze zaproszenie na stdout); `POST /drasl/api/v3/users` {username = `DefaultAdmins`, password, inviteCode, `requestApiToken: true`} → `{user: {isAdmin: true}, apiToken}`; token działa dla `POST/GET /invites`, `GET /users`; zgubiony token: `POST /login`.
- [x] Operacje admina w API v3 (Drasl 4.0.2, `main.go`) → `GET /users`, `GET /players`, `GET|POST /invites`, `DELETE /invites/:code`, `PATCH /users/:uuid` (`password`, `isLocked` = ban, `isAdmin`, `resetApiToken`), `DELETE /users/:uuid` — wszystko, czego potrzebują `invite` i `user` (2026-12-12).
- [x] Kopia poza serwer → oba: `backup.remote = "rsync:…"` albo `"rclone:…"` (narzędzie instaluje admin) (2026-12-12).
- [ ] Przypinanie obrazów Caddy/Drasla/itzg po digest zamiast po tagu (plan z ADR-0011 nie wdrożony) — czy warto, skoro `update` i tak podmienia tagi z nową wersją `blopctl`?
- [ ] `network.listen` przyjmuje tylko loopback, więc wariant „zewnętrzne proxy na innej maszynie (np. VPS przed domowym
  serwerem przez WireGuard)”, opisany dla `prod.sh` (`BEHIND_PROXY=<adres WG>:8480`), w `blopctl` nie jest możliwy — dopuścić
  adresy prywatne/WireGuard, jeśli docelowa topologia z ADR-0007 tego wymaga?
- [ ] Czy `blopctl status`/`doctor` ma ostrzegać, że hub na serwerze jest starszy niż najnowsze wydanie launchera (gracze z 0.7.0 przy hubie 0.4.0)?

## Powiązane

- [ADR-0011](../01-project/decisions/ADR-0011.md) — decyzje; [vps-server](vps-server.md), [deployment](deployment.md),
  [server-setup-guide](server-setup-guide.md) — stack i dawne ręczne wdrożenie, które `blopctl` zastępuje.
- [pack-builder](pack-builder.md) — `blopctl pack` (przepisany w 0.5.0, propozycje w 0.7.0); [game-server](game-server.md) — `blopctl game`;
  [drasl-auth-server](../02-minecraft/drasl-auth-server.md) — API zaproszeń i kont.
- [ci-release](ci-release.md) — wydania; [ADR-0009](../01-project/decisions/ADR-0009.md) — hub; [ADR-0010](../01-project/decisions/ADR-0010.md) — wspólny klient Modrinth;
  [ADR-0017](../01-project/decisions/ADR-0017.md) — propozycje paczek; [app-structure](app-structure.md) — `blop-core`.
