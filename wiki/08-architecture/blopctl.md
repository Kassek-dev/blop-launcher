---
id: blopctl
title: blopctl — instalator i program zarządzania serwerem
category: architecture
status: draft
updated: 2026-12-13
depends_on: [ADR-0011, vps-server, deployment]
related: [pack-builder, server-setup-guide, ci-release, drasl-auth-server, ADR-0009, ADR-0010, app-structure]
sources: [https://github.com/unmojang/drasl/blob/v4.0.2/main.go, https://github.com/unmojang/drasl/blob/v4.0.2/api.go]
---

# blopctl — instalator i program zarządzania serwerem

> **TL;DR:** `blopctl` to jedna binarka w Rust (crate `server/blopctl`), która instaluje i obsługuje serwer Blop:
> kreator `setup`, usługi w Dockerze z generowanym compose, `blop.service` w systemd, konfiguracja `/etc/blop/blop.toml`,
> dane `/var/lib/blop/`. Wersja 0.2.0 zastępuje `prod.sh` (instalacja, status, doctor, update, zaproszenia, gracze, kopie);
> przepisanie pack-buildera i serwer gry — 0.3.0. **Stan: wydane w 0.2.0 (2026-12-12)** (sekcja „Stan implementacji”).

## Kontekst

[ADR-0011](../01-project/decisions/ADR-0011.md) zastępuje ręczne wdrożenie ([server-setup-guide](server-setup-guide.md),
`prod.sh`) instalatorem i programem zarządzania. Ta strona opisuje, jak `blopctl` jest zbudowany, zanim powstanie kod.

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
| obrazy `ghcr.io/kassek-dev/blop-hub:X.Y.Z` | multi-arch (amd64, arm64); Caddy i Drasl — oficjalne obrazy przypięte w `blopctl` po digest |

### Instalacja

```bash
curl -fsSL https://github.com/Kassek-dev/blop-launcher/releases/latest/download/install.sh | sudo sh
```

`install.sh`:
1. Sprawdza: root, Linux, architektura (`uname -m`), `curl` lub `wget`.
2. Pobiera `blopctl-<arch>`, `SHA256SUMS`, `SHA256SUMS.sig` z tego samego wydania.
3. Weryfikuje sumę (`sha256sum`); podpis sprawdza **sam `blopctl`** po pobraniu (`blopctl self-verify`, klucz publiczny wkompilowany)
   — w sh nie ma Ed25519. Kolejność: suma → uruchomienie tylko `self-verify` → instalacja do `/usr/local/bin/blopctl`.
4. Uruchamia `blopctl setup` (z `</dev/tty`, żeby kreator działał mimo `curl | sh`); `--yes`/plik odpowiedzi przekazywane dalej.

### Kreator `blopctl setup`

Pytania (domyślne w nawiasach, wszystkie też jako flagi / `--answers file.toml` do automatyzacji i CI):

| # | Pytanie | Uwagi |
|---|---------|-------|
| 1 | Rola maszyny: usługi Blop / serwer gry / obie | serwer gry od 0.3.0 |
| 2 | Domena (np. `bloppo.pl`) | sprawdza rekordy `auth.`, `packs.`, `hub.` → IP tej maszyny; ostrzega przy adresach Cloudflare (proxy) |
| 3 | Nick admina | konto Drasla z `DefaultAdmins` |
| 4 | Hasło admina | kreator sam rejestruje konto przez API (kod z pierwszego startu Drasla) i zapisuje token API — bez kroku w przeglądarce |
| 5 | Porty 80/443 | wykrywa, czy są zajęte; jeśli przez inne proxy (Caddy/nginx) → tryb „za proxy” (`127.0.0.1:8480`) + gotowy fragment konfiguracji do wklejenia |
| 6 | Kopie zapasowe: codziennie? ile trzymać (14)? kopia poza serwer (rsync/rclone, opcjonalnie) | timer systemd |
| 7 | Klucz podpisu katalogu: wygeneruj nowy / wczytaj istniejący | wypisuje klucz publiczny do `BLOP_CATALOG_PUBKEYS` |

Potem: instalacja Dockera (oficjalne repo dla Debian/Ubuntu; inne systemy — komunikat), zapis konfiguracji, `blop.service`,
start, `doctor`, podsumowanie (adresy, klucz publiczny, link zaproszenia dla pierwszego gracza).

Przywracanie (archiwum sprawdzane przed rozpakowaniem: tylko pliki i foldery w znanych katalogach — bez dowiązań, ścieżek bezwzględnych i `..`; z ustawień kopii przechodzą domena, admin, sieć i liczba kopii — obrazy nigdy, `backup.remote` tylko po potwierdzeniu albo z `--remote`): `blopctl setup --restore <kopia.tar.gz>` — ten sam kreator, ale dane i klucze z kopii (przeprowadzka `bloppo.pl`;
format kopii z `prod.sh backup` też wczytywany).

### Układ plików

| Ścieżka | Zawartość | Prawa |
|---------|-----------|-------|
| `/usr/local/bin/blopctl` | program | 0755 root |
| `/etc/blop/blop.toml` | konfiguracja (poniżej) | 0644 root |
| `/etc/blop/admin.token` | token API konta admina w Drasl (`setup`, `blopctl admin login`) | 0600 root |
| `/var/lib/blop/compose.yaml`, `Caddyfile`, `drasl/config.toml` | **generowane** przez `blopctl` (nagłówek „nie edytuj”) | 0644 |
| `/var/lib/blop/{drasl,hub,packs-src,public,caddy}/` | dane usług (`packs-src/<id>/pack.toml`, `overrides/`, `announcements.json`) — nazwy jak `server/data/` z `prod.sh`, więc jego kopie przywracają się bez zmian | `hub`, `packs-src`, `public`: uid 1000 (użytkownik `node` w obrazach) |
| `/var/lib/blop/secrets/` | `catalog-signing.key` (+ `.pub`), `curseforge.key` — tutaj, nie w `/etc`, bo pisze je `blopctl pack` jako uid 1000 (wcześniej kontener pack-buildera) | 0700, uid 1000 |
| `/var/backups/blop/` | kopie `blop-<data>.tar.gz` | 0700 root |
| `/etc/systemd/system/blop.service`, `blop-backup.{service,timer}` | jednostki | |
| `/usr/share/bash-completion/completions/blopctl`, `/usr/local/share/zsh/site-functions/_blopctl`, `/usr/share/fish/vendor_completions.d/blopctl.fish`, `/usr/local/share/man/man1/blopctl.1` | podpowiadanie, man (`setup` zapisuje) | |

`blop.toml`:

```toml
version = 1
role = ["services"]            # services, game
domain = "bloppo.pl"
admin = "blopadmin"

[network]
mode = "direct"                # direct (80/443) | proxy
listen = "127.0.0.1:8480"      # tylko mode = "proxy"

[backup]
daily = true
keep = 14
remote = ""                    # np. "rclone:b2:blop" albo "rsync:user@host:/backups/blop"

[updates]
check = true                   # status pokazuje nową wersję; bez automatycznych aktualizacji
```

`blopctl config get|set <klucz> [wartość]` zmienia plik i (jeśli trzeba) regeneruje compose + restartuje usługi.

### Komendy (0.2.0)

| Komenda | Działanie |
|---------|-----------|
| `setup [--domain …] [--admin …] [--mode direct\|proxy] [--restore PLIK] [--yes]` | kreator (wyżej); każda odpowiedź też flagą, hasło `--password-file` / `BLOP_ADMIN_PASSWORD` |
| `status` | usługi (kontenery, zdrowie), adresy, wersja + „dostępna X.Y.Z”, ostatnia kopia, liczba graczy/paczek |
| `start` / `stop` / `restart [usługa]` | przez `systemctl` (`blop.service` uruchamia `docker compose up`) |
| `logs [usługa] [-f] [-n N]` | logi kontenerów |
| `doctor` | kontenery, DNS (IP vs adres publiczny z api.ipify.org, zakresy Cloudflare), w trybie proxy lokalny port, HTTPS `auth.`/`hub.`, katalog + **podpis kluczem serwera**, dysk, wiek kopii i timer, kopia poza serwer, prawa `secrets/`, token admina, nowa wersja; kod wyjścia 1 przy błędach |
| `update [--check] [--to X.Y.Z] [--rollback]` | lista zmian z GitHuba → kopia → nowa binarka (podpis + suma) → `config apply --pull` nową wersją → `doctor`; błąd = automatyczny powrót (`blopctl.old`) |
| `invite create [--count N]` / `invite list` / `invite revoke <kod>` | zaproszenia przez API Drasla (link `blop://invite/<kod>` + strona www) |
| `user list` / `user ban <nick>` / `user unban <nick>` / `user password <nick>` / `user delete <nick>` | konta (API Drasla; konto admina chronione przed ban/delete) |
| `admin login` | nowy token admina (zgubiony token, po przywróceniu cudzej kopii) |
| `backup` / `backup list` / `restore <plik>` | kopie (spójne: zatrzymanie Drasla i huba na czas kopii, jak `prod.sh backup`; `backup.remote` → rsync/rclone); przywraca też kopie z `prod.sh` |
| `pack …`, `announce …` | od 0.5.0 natywnie w Rust (`src/pack/`, port dawnego `tools/pack-builder` 1:1: te same pliki, podpis, schematy wbudowane w binarkę); jako root `blopctl` uruchamia sam siebie jako uid 1000 (prawa dawnego kontenera — symlink w `packs-src` nie da roota). Podkomendy: `list`, `init`, `add`, `remove`, `set-server`, `update`, `release`, `verify`, `keygen`, `icon`, `banner`; `announce add|list|remove`. 0.2.0–0.4.x: obraz `blop-pack-builder` |
| `pack icon <paczka> <plik.png>` / `pack banner <paczka> <plik>` / `… --remove` | (0.5.0, F-41) natywnie: sprawdza obraz (ikona: kwadratowy PNG 16–1024 px, ≤ 1 MB; baner: PNG szerszy niż wyższy albo WebP, ≤ 4 MB), kopiuje do `packs-src/<id>/` i ustawia `icon`/`banner` w `[pack]` pack.toml (`--remove` zakomentowuje); publikacja przy `pack release`. Bez ikony launcher rysuje ją z id paczki |
| `cape add <id> <plik.png> [--name …]` / `cape list` / `cape remove <id>`; `skin add <id> <plik.png> [--name …] [--slim]` / `skin list` / `skin remove <id>` | (0.5.0, F-22, [ADR-0014](../01-project/decisions/ADR-0014.md)) natywnie: galeria peleryn — PNG 64×32 do 64 KB w `public/capes/<id>.png` + `capes/index.json` (id, nazwa, sha256), zapis jako uid 1000; launcher pokazuje ją w Konto → Peleryna; skiny tak samo (`skins/`, PNG 64×64 lub 64×32, `slim` w indeksie) |
| `reports [N]` / `report <KOD>` | zgłoszenia awarii (hub) |
| `config show\|get\|set\|apply [--pull]` | `set` dla `network.*`, `backup.*`, `updates.check`, `images.*`; `domain`/`admin` tylko przez przeprowadzkę |
| `uninstall [--purge]`, `completions <shell>`, `--version` | |

**0.3.0:** `game …` — serwery gry na paczkę, rola `game` w kreatorze (`setup --role services|both|game [--catalog-key …]`),
`config set role services,game`, `pack set-server`, `game token` (token raportów do huba: na maszynie z usługami wypisuje, na
maszynie tylko z grą zapisuje; kreator pyta o niego przy roli `game`) — szczegóły: [game-server](game-server.md).
Później: `pack` natywnie w Rust, panel www (`blopctl web` / usługa).

### Budowa programu

- Crate **`server/blopctl`** — osobny workspace i `Cargo.lock`, zależność ścieżką od `blop-core`.
- `blop-core` zyskuje feature `client` (domyślny) dla zależności tylko-launcherowych (`keyring` — D-Bus na serwerze zbędny);
  `blopctl` używa `default-features = false` (podpisy, typy katalogu, klient HTTP, Modrinth od 0.3.0).
- Biblioteki: `clap` (+ `clap_complete`, `clap_mangen`), `inquire` (pytania), `toml`, `reqwest` (rustls), `ed25519-dalek`.
  Docker przez CLI `docker compose` (bez demona API w Rust — prościej, te same komunikaty błędów).
- Komunikaty i pomoc **tylko po polsku** (0.2.0; administratorzy to właściciel i znajomi) — angielski, jeśli kiedyś potrzebny.
- `BLOP_ROOT` (wszystkie ścieżki pod wskazanym folderem, bez systemd i bez roota) + `BLOP_PROJECT` (nazwa projektu compose) —
  próby lokalne obok dev-stacku; ukryte flagi `setup --hub-image/--no-pull` dla obrazów zbudowanych lokalnie (`--pack-builder-image` od 0.5.0 ignorowana).
- Kod `compose.yaml`, `Caddyfile`, `config.toml` Drasla — szablony wkompilowane (`include_str!`) i wypełniane z `blop.toml`;
  `server/compose*.yaml` z repo zostają dla `dev.sh` i porównywane w teście z wygenerowanym (żeby się nie rozjechały).

### Testy i CI

- Jednostkowe: generowanie compose/Caddyfile/Drasla dla obu trybów sieci, parsowanie `blop.toml`, migracje wersji konfiguracji.
- CI job `blopctl`: fmt, clippy, testy; potem na runnerze **jako root z systemd i Dockerem**: jednorazowy klucz wydań →
  `install.sh` z lokalnych plików (`BLOP_BASE_URL=file://…`) → `setup --yes` (`ci.localhost`, tryb direct) → status, zaproszenie,
  rejestracja gracza, ban (logowanie 403) / unban, ochrona admina, `pack init`, `config set`, HTTPS przez Caddy →
  `backup` → `uninstall --purge` → `setup --restore` (konta, paczki, ustawienia wracają). `rehearsal.sh` zostaje, dopóki działa `prod.sh`.
- Wydanie (`release.yml`): `blopctl` statycznie (musl) na x86_64 i aarch64 (natywny runner `ubuntu-24.04-arm`) z kluczem
  `BLOPCTL_RELEASE_PUBKEY`; obrazy `blop-hub` i `blop-pack-builder` (amd64 + arm64) do GHCR; `SHA256SUMS` podpisany
  sekretem `BLOPCTL_SIGNING_KEY` (`tools/release_sign.mjs`), `install.sh` — do szkicu wydania.

### Stan implementacji (2026-12-12)

- Zrobione: wszystkie komendy z tabeli, `install.sh`, `tools/release_sign.mjs`, joby CI i wydania, `bump_version.py` obejmuje `blopctl`.
- Sprawdzone lokalnie (piaskownica `BLOP_ROOT`, tryb proxy): setup od zera (konto admina przez API, klucz katalogu), zaproszenia,
  ban/unban/hasło/usunięcie, `pack`/`announce`, kopia, przywrócenie kopii z `prod.sh` (`rehearsal.sh`), przeprowadzka
  `uninstall --purge` → `setup --restore` (domena, admin, tryb i porty z kopii, ten sam klucz katalogu); `install.sh` z podpisem
  i odrzuceniem podrobionego podpisu; statyczna binarka musl (4,4 MB).
- Wydanie 0.2.0 (2026-12-12): klucz wydań ustawiony (kopia u właściciela `~/.tauri/blopctl-release.key`); pliki serwera sprawdzone
  po pobraniu (sumy, `self-verify`, statyczne binarki x86_64/aarch64); obrazy `blop-hub`/`blop-pack-builder` 0.2.0 (amd64 + arm64)
  pobierają się anonimowo — pakiety GHCR dziedziczą widoczność publicznego repo; opublikowany `install.sh --no-setup` działa.

## Wpływ na launcher

Brak zmian w kontrakcie (katalog, manifesty, hub). Po stronie launchera: wspólna wersja wydań i sekcja „Serwer” w opisach
wydań; `blop-core` ma feature `client` (domyślny: `keyring`, moduł `auth::store`), `blopctl` buduje go bez niego.

## Otwarte pytania

- [x] Jedna wersja dla launchera i serwera (tag `vX.Y.Z`) zamiast `server-v*` → **tak** (2026-12-12).
- [x] Rejestracja admina przez API → **działa** (spike na czystym Drasl 4.0.2, 2026-12-12): pierwszy start loguje `No users found! Here's an invite URL: …?invite=<kod>`; `POST /drasl/api/v3/users` {username = `DefaultAdmins`, password, inviteCode, `requestApiToken: true`} → `{user: {isAdmin: true}, apiToken}`; token działa dla `POST/GET /invites`, `GET /users`; zgubiony token: `POST /login`.
- [x] Operacje admina w API v3 (Drasl 4.0.2, `main.go`) → `GET /users`, `GET /players`, `GET|POST /invites`, `DELETE /invites/:code`, `PATCH /users/:uuid` (`password`, `isLocked` = ban, `isAdmin`, `resetApiToken`), `DELETE /users/:uuid` — wszystko, czego potrzebują `invite` i `user` (2026-12-12).
- [x] Kopia poza serwer → oba: `backup.remote = "rsync:…"` albo `"rclone:…"` (narzędzie instaluje admin) (2026-12-12).

## Powiązane

- [ADR-0011](../01-project/decisions/ADR-0011.md) — decyzje; [vps-server](vps-server.md), [deployment](deployment.md),
  [server-setup-guide](server-setup-guide.md) — obecny stack i ręczne wdrożenie, które `blopctl` zastępuje.
- [pack-builder](pack-builder.md) — `blopctl pack` (przepisany w 0.5.0); [drasl-auth-server](../02-minecraft/drasl-auth-server.md) — API zaproszeń i kont.
- [ci-release](ci-release.md) — wydania; [ADR-0009](../01-project/decisions/ADR-0009.md) — hub; [ADR-0010](../01-project/decisions/ADR-0010.md) — wspólny klient Modrinth;
  [app-structure](app-structure.md) — `blop-core`.
