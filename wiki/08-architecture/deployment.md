---
id: deployment
title: Wdrożenie, konfiguracja dev/produkcja i kopie zapasowe
category: architecture
status: verified
updated: 2026-12-14
depends_on: [vps-server, ci-release, ADR-0007, ADR-0009]
related: [ADR-0006, ADR-0008, self-update, pack-builder, server-setup-guide, blopctl, game-server]
sources: [app/src-tauri/build.rs, .github/workflows/release.yml, server/dev.sh, server/prod.sh, server/rehearsal.sh, server/compose.yaml, server/compose.proxy.yaml, server/blopctl/src/backup.rs, server/blopctl/src/service.rs, server/blopctl/src/main.rs, https://docs.docker.com/engine/install/debian/, https://caddyserver.com/docs/automatic-https]
---

# Wdrożenie, konfiguracja dev/produkcja i kopie zapasowe

> **TL;DR:** Kod jest jeden dla dev i produkcji — nic nie jest „podmieniane w liniach”. Launcher dostaje adres katalogu i klucze
> **przy budowaniu** (zmienne GitHub wstrzykiwane przez `release.yml` po tagu `v*`), a resztę adresów (`auth.`, `hub.`) z podpisanego
> katalogu. Serwer: **produkcja — `blopctl`** (instalator, generowany compose, `blopctl backup`/`update`, [blopctl](blopctl.md));
> lokalnie `./dev.sh` (`*.localhost`) na plikach compose z repo. `./prod.sh` (VM, `.env`) i `./rehearsal.sh` to **dawny**
> sposób produkcji (do 2026-12-13) — zostają jako plan awaryjny i do wczytywania starych kopii. Kopia + kopia poza serwer
> chroni konta i klucz katalogu.

> **Od wersji 0.2.0** serwer instaluje się jedną komendą i obsługuje programem `blopctl` ([blopctl](blopctl.md), ADR-0011):
> `curl -fsSL https://github.com/Kassek-dev/blop-launcher/releases/latest/download/install.sh | sudo sh`.
> Sekcje o `prod.sh` niżej opisują **dawny** sposób (`git clone` + `prod.sh`) — oznaczone „(dawne)”; odpowiedniki `blopctl`
> podano obok. **`bloppo.pl` działa już na `blopctl`** (przeprowadzka
> 2026-12-13: `./prod.sh down` + `./prod.sh backup` → `sudo blopctl setup --restore <kopia> --role both` na tej samej maszynie;
> tryb proxy z kopii, konfiguracja systemowego Caddy bez zmian; stary `~/blop-launcher` jako plan awaryjny:
> `sudo blopctl stop` → `./prod.sh up`).

## Kontekst

Właściciel chce dalej rozwijać launcher na lokalnym stacku Dockera (serwer gry, paczki, logowanie, hub), a wydania mają same
trafiać w produkcyjne domeny i klucze (2026-12-12). Przed pierwszym wdrożeniem potrzebna jest instrukcja, kopie zapasowe
i próba całego procesu bez prawdziwej domeny.

## Szczegóły

### Skąd launcher bierze konfigurację

| Wartość | Debug (`npm run app`) | Wydanie (tag `v*` → `release.yml`) |
|---------|-----------------------|-------------------------------------|
| Adres katalogu `BLOP_CATALOG_URL` | domyślnie `https://packs.localhost/catalog.json` | zmienna GitHub `BLOP_CATALOG_URL` (musi być `https://`, bez `localhost` — sprawdza job `check`) |
| Klucze katalogu `BLOP_CATALOG_PUBKEYS` | `server/data/secrets/catalog-signing.pub` (dev) | zmienna GitHub `BLOP_CATALOG_PUBKEYS` |
| Serwer kont, hub | z podpisanego katalogu (`authServer`, `hubServer`) | to samo — `blopctl pack` bierze adresy z domeny (`blop.toml`; w `prod.sh`/`dev.sh`: `.env` → `scripts/pack.sh`) |
| Klucz aktualizacji | brak → aktualizacje wyłączone (`kind: dev`) | `TAURI_UPDATER_PUBKEY` (zmienna) + podpis sekretem `TAURI_SIGNING_PRIVATE_KEY` |
| Zaufanie do lokalnego CA | `server/data/caddy-root.crt` automatycznie | nie (Let's Encrypt); ręcznie tylko przez `BLOP_EXTRA_CA_FILE` |
| Folder danych | `blop-launcher-dev` | `blop-launcher` (ADR-0008) |
| Identyfikator / okno | `…blop-launcher.dev`, „Blop Launcher Dev”, „· DEV” w pasku | `io.github.kassek-dev.blop-launcher` |
| Rejestracja `blop://` | tylko z `BLOP_DEV_DEEPLINK=1` | zawsze (instalator / AppImage) |

Wartości są wkompilowane przez `app/src-tauri/build.rs` (`env!`), więc gotowa binarka nie ma przełącznika „dev/prod”
i nie zawiera adresów dev. Zmiana domeny = zmiana zmiennych GitHub i nowe wydanie; zmiana `auth.`/`hub.` = tylko nowy katalog.
Debug i zainstalowane wydanie mogą działać obok siebie (osobne dane, osobna pojedyncza instancja).

Sprawdzone w próbie (2026-12-12): `tauri build` z `BLOP_CATALOG_URL=https://packs.prod.localhost/catalog.json` i kluczem próby →
w binarce jest tylko ten adres i klucz (brak `packs.localhost`), launcher logował się, pobrał podpisany katalog i działał z hubem.

### Serwer: tryby uruchomienia

| | `./dev.sh` | `./rehearsal.sh` (dawne) | `./prod.sh` (dawne) | `blopctl` (produkcja) |
|---|---|---|---|---|
| Konfiguracja | `.env.dev` (w repo) | `.env.rehearsal` (w repo) | `.env` (tylko na VM, w `.gitignore`) | `/etc/blop/blop.toml` |
| Compose | `compose.yaml` + `compose.dev.yaml` | `compose.yaml` | `compose.yaml` (+ `compose.proxy.yaml`) | generowany `/var/lib/blop/compose.yaml` (te same obrazy, Caddyfile i szablon Drasla — pilnuje test) |
| Domena / TLS | `*.localhost`, lokalne CA | `*.prod.localhost`, lokalne CA | `DOMAIN`, Let's Encrypt | `domain`, Let's Encrypt (albo TLS w zewnętrznym proxy) |
| Dane | `data/` | `data-rehearsal/`, projekt `blop-rehearsal` | `data/` | `/var/lib/blop/` (certyfikaty Caddy w `caddy/data`, nie w wolumenie) |
| Dodatki | serwer gry, seed, smoke, `pack` | — | `pb` | `game`, kopie z timerem, `update`, `doctor` |

Próba `blopctl` bez roota obok dev-stacku: `BLOP_ROOT` + `BLOP_PROJECT` (opis w [blopctl](blopctl.md) i `server/README.md`).

Gdy porty 80/443 zajmuje już inne proxy z TLS (np. systemowy Caddy z innymi stronami), `.env` dostaje `BEHIND_PROXY=127.0.0.1:8480`:
`prod.sh` dołącza `compose.proxy.yaml` i Caddy Blop serwuje zwykłe HTTP pod tym adresem ([server-setup-guide](server-setup-guide.md), wariant C).

`compose.yaml` przyjmuje `DATA_DIR` (wszystko, co warte kopii) i `HUB_USER` (właściciel `DATA_DIR/hub`). Dev i próba używają
portów 80/443 — przed próbą `./dev.sh down` (dane zostają), potem `./dev.sh up`. CI uruchamia próbę po teście dev-stacku.

### Pierwsze wdrożenie (VM na Proxmoxie) — dawne, `prod.sh`

**Obecnie:** system + DNS jak w [server-setup-guide](server-setup-guide.md) kroki 1–4, potem `install.sh | sudo sh` (kreator
`blopctl setup` robi kroki 2–9 poniżej sam: Docker, usługi, konto admina przez API, klucz katalogu, timer kopii) i wydanie
launchera ze zmiennymi z podsumowania kreatora.

Pełna instrukcja od czystego Ubuntu Server (system, SSH, Docker, DNS, WireGuard, serwer gry, lista danych do przekazania):
[server-setup-guide](server-setup-guide.md). Skrót:

1. 🧑 DNS: `auth.`, `packs.`, `hub.` → publiczny adres; porty TCP 80/443 (i UDP 443) przez WireGuard do VM (ADR-0007).
2. Docker z oficjalnego repozytorium ([instrukcja](https://docs.docker.com/engine/install/debian/)) + `git`, `curl`;
   użytkownik admina w grupie `docker`.
3. `git clone https://github.com/Kassek-dev/blop-launcher.git && cd blop-launcher/server`
4. `cp .env.example .env` → `DOMAIN=twojadomena.pl`, `DRASL_ADMIN=…`
5. `./prod.sh init && ./prod.sh up` — Caddy pobiera certyfikaty (HTTP-01; porty muszą już działać). `./prod.sh status` → 3× 200/404.
6. `./prod.sh admin` → otwórz link i zarejestruj konto admina (nazwa = `DRASL_ADMIN`). Zaproszenia dla graczy: `https://auth.<domena>/web/admin`.
7. `./prod.sh keygen` (raz!) → wpisz w GitHub → Settings → Variables: `BLOP_CATALOG_PUBKEYS` (wypisany klucz) i
   `BLOP_CATALOG_URL=https://packs.<domena>/catalog.json`.
8. Paczki: skopiuj `packs-src/<id>` (lub `./prod.sh pb init <id>`, `pb add …`) i `./prod.sh pb release <id>`.
9. `./prod.sh backup` i skopiuj plik poza VM (patrz niżej).
10. Wydanie launchera: `python3 tools/bump_version.py 0.1.0`, commit, `git tag v0.1.0 && git push --tags` → szkic wydania
    na GitHub → opublikuj ([ci-release](ci-release.md)).
11. Serwer gry: [server/game/compose.yaml](../../server/game/compose.yaml) z `AUTH_URL=https://auth.<domena>/authlib-injector`.

### Kopie zapasowe

**`blopctl`:** `sudo blopctl backup` (i `blop-backup.timer` codziennie ok. 04:00–04:30, `Persistent=true`) zatrzymuje Drasla i hub
na czas kopii, pakuje `drasl hub secrets packs-src public` + ustawienia do `/var/backups/blop/blop-<data>.tar.gz` (0600), zostawia
`backup.keep` (14) ostatnich i — gdy ustawione `backup.remote` (`rsync:…`/`rclone:…`) — kopiuje archiwum poza serwer. Światy
serwerów gry: osobne kopie w `/var/backups/blop/game/<paczka>/` (7). `blopctl restore <plik>` i `setup --restore` sprawdzają
archiwum przed rozpakowaniem i wczytują też kopie z `prod.sh`. Certyfikaty Caddy nie są w kopii.

**(dawne) `prod.sh`:** `./prod.sh backup` zatrzymuje Drasla i hub na kilka sekund (spójne pliki SQLite; Caddy dalej serwuje paczki), pakuje
`drasl/ hub/ secrets/ packs-src/ public/` i `.env` do `backups/blop-<data>.tar.gz` (prawa 600) i zostawia 14 ostatnich (`BACKUP_KEEP`).
Kopia zawiera **klucz podpisu katalogu** — jego utrata oznacza nowe wydanie launchera z nowym kluczem dla wszystkich graczy.

- Codziennie (crontab admina): `30 4 * * * cd ~/blop-launcher/server && ./prod.sh backup >> backups/backup.log 2>&1`
- 🧑 Kopia poza VM: np. Proxmox Backup Server dla całej VM i/lub `rsync`/`rclone` folderu `backups/` na inny dysk lub chmurę
  (szyfrowanie po stronie klienta — w środku jest klucz).
- Odtworzenie: `./prod.sh restore backups/blop-….tar.gz` (stare dane odkłada do `data.before-restore-…`). Sprawdzone w próbie:
  skasowanie całego `data-rehearsal/` → restore → gracz loguje się, katalog ma ten sam klucz.
- Certyfikaty Caddy (wolumen `caddy-data`) nie są w kopii — Caddy pobierze nowe.

### Aktualizacja serwera

**`blopctl`:** `sudo blopctl update` — lista zmian z GitHuba → kopia → nowa binarka (podpis + suma) → `config apply --pull`
(nowe obrazy, m.in. hub tej samej wersji) → `doctor`; błąd = powrót (`blopctl.old`, `update --rollback`). Nic nie aktualizuje się
samo — `updates.check` tylko pokazuje nową wersję w `status`.

**(dawne):** `./prod.sh update` = `git pull --ff-only`, odświeżenie konfiguracji Drasla, `pull` przypiętych obrazów (Caddy, Drasl),
przebudowa huba, restart (`pb`/`keygen` budują `blopctl` przez cargo albo biorą `BLOPCTL_BIN`). Dane zostają. Przed większą zmianą: `./prod.sh backup`.

### Przeniesienie na inny serwer

Pierwsze wdrożenie (2026-12-12) stoi tymczasowo na publicznym VPS właściciela (`bloppo.pl`, za systemowym Caddy — dziś `blopctl`
w trybie proxy); docelowo stack może trafić na inny serwer. Dopóki domena i klucz katalogu się nie zmieniają, **launchery graczy
niczego nie zauważą** (adres katalogu i klucz są w wydaniu, konta i znajomi są w kopii).

**`blopctl`:** stary serwer `sudo blopctl backup` (+ `game backup <paczka>` dla świata) → `scp` archiwum → nowy serwer
`install.sh … | sudo sh -s -- --restore <plik>` (albo `--no-setup`, potem `sudo blopctl setup --restore <plik>`) → przełączenie
DNS/proxy → `blopctl doctor` → stary: `sudo blopctl stop`. Tak przebiegła przeprowadzka `prod.sh` → `blopctl` 2026-12-13.

**(dawne) `prod.sh`:**

1. Nowy serwer: kroki 1–5 z [server-setup-guide](server-setup-guide.md) (system, Docker, repo, `.env` z tą samą `DOMAIN`;
   `BEHIND_PROXY` tylko jeśli tam też stoi inne proxy).
2. Stary serwer: `./prod.sh backup` → skopiuj archiwum na nowy (`scp`).
3. Nowy serwer: `./prod.sh restore <plik>` (odtwarza konta, hub, klucz katalogu, paczki).
4. Przełącz ruch: rekordy DNS `auth.`/`packs.`/`hub.` albo `reverse_proxy` w zewnętrznym proxy na nowy adres; poczekaj na certyfikaty
   (`./prod.sh status`).
5. Stary serwer: `./prod.sh down` (dane zostaw kilka dni jako zapas); serwer gry — `AUTH_URL` bez zmian.

Między kopią a przełączeniem nowe rejestracje i zmiany skinów na starym serwerze przepadną — rób to wieczorem, z ogłoszeniem.

### Codzienna praca admina

| Zadanie | `blopctl` (produkcja) | (dawne) `prod.sh` |
|---------|-----------|-----------|
| Nowa wersja paczki | `sudo blopctl pack update <id>` / `pack add <id> modrinth:<slug>` → `sudo blopctl pack release <id>` | `./prod.sh pb update <id>` → `./prod.sh pb release <id>` |
| Ogłoszenie dla graczy (F-34) | `sudo blopctl announce add "Restart o 20:00" --important --days 1` (`--pack <id>` = przy paczce); `announce list`, `announce remove <id>` | `./prod.sh pb announce …` — **nie działa** od 0.5.0 (`pb` przekazuje tylko `pack …`); zamiast tego `scripts/pack.sh data <domena> announce …` |
| Propozycje paczek (F-31) | `sudo blopctl pack proposals`, `pack import <nr> <id>` | — |
| Zgłoszenia awarii (F-26) | `sudo blopctl reports`, `report BLOP-XXXX-XXXX` | `./prod.sh reports`, `./prod.sh report …` |
| Zaproszenia, konta | `sudo blopctl invite create`, `user …` | panel www Drasla |
| Serwer gry | `sudo blopctl game status`, `game …` ([game-server](game-server.md)) | ręczny `server/game/compose.yaml` |
| Logi | `sudo blopctl logs [caddy\|drasl\|hub] -f` | `./prod.sh logs [caddy\|drasl\|hub]` |
| Stan | `sudo blopctl status`, `blopctl doctor` | `./prod.sh status` |

## Wpływ na launcher

- Funkcje launchera zależne od nowych tras huba działają dopiero po `blopctl update` na serwerze — launcher musi łagodnie
  obsłużyć starszy hub (brak trasy).
- Rozwój nowych funkcji odbywa się na dev-stacku bez zmian w procesie wydań; nowa usługa serwerowa = nowy serwis w `compose.yaml`
  + (jeśli launcher musi ją znaleźć) pole w podpisanym katalogu, jak `hubServer`.
- `npm run app` (w `app/`) uruchamia wersję deweloperską z osobnym identyfikatorem i danymi; testy `blop://` — `BLOP_DEV_DEEPLINK=1 npm run app`.

## Otwarte pytania

- [ ] 🧑 Gdzie trzymać kopie poza VM (PBS, drugi dysk, chmura)? — `blopctl` obsługuje `backup.remote` (rsync/rclone); na `bloppo.pl` jeszcze nieustawione (TODO.md).
- [ ] Monitoring dostępności (np. Uptime Kuma lub zewnętrzny ping) — po becie.
- [x] Automatyczne aktualizacje serwera → **nie**: `blopctl update` ręcznie, `updates.check` tylko informuje (ADR-0011).
- [ ] Kiedy usunąć `prod.sh`, `rehearsal.sh`, `compose.proxy.yaml` i stary `~/blop-launcher` na VPS (TODO: „po tygodniu bez problemów”)? `blopctl restore` i tak czyta stare kopie.
- [ ] Hub na produkcji (0.4.0) jest starszy niż wydany launcher 0.7.0 — `sudo blopctl update` czeka na właściciela; czy po każdym wydaniu przypominać o aktualizacji serwera (np. w `doctor`)?

## Powiązane

- [server-setup-guide](server-setup-guide.md) — instrukcja krok po kroku od czystego Ubuntu Server.
- [blopctl](blopctl.md) — obecny sposób instalacji i obsługi; [game-server](game-server.md) — serwery gry.
- [vps-server](vps-server.md), [ci-release](ci-release.md), [ADR-0007](../01-project/decisions/ADR-0007.md),
  [ADR-0009](../01-project/decisions/ADR-0009.md), [ADR-0006](../01-project/decisions/ADR-0006.md),
  [ADR-0008](../01-project/decisions/ADR-0008.md), [self-update](../04-launcher/self-update.md), [pack-builder](pack-builder.md)
