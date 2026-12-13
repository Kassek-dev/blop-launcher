---
id: deployment
title: Wdrożenie, konfiguracja dev/produkcja i kopie zapasowe
category: architecture
status: draft
updated: 2026-12-13
depends_on: [vps-server, ci-release, ADR-0007, ADR-0009]
related: [ADR-0006, ADR-0008, self-update, pack-builder, server-setup-guide]
sources: [https://docs.docker.com/engine/install/debian/, https://caddyserver.com/docs/automatic-https]
---

# Wdrożenie, konfiguracja dev/produkcja i kopie zapasowe

> **TL;DR:** Kod jest jeden dla dev i produkcji — nic nie jest „podmieniane w liniach”. Launcher dostaje adres katalogu i klucze
> **przy budowaniu** (zmienne GitHub wstrzykiwane przez `release.yml` po tagu `v*`), a resztę adresów (`auth.`, `hub.`) z podpisanego
> katalogu. Serwer: `./dev.sh` (lokalnie, `*.localhost`) i `./prod.sh` (VM, `.env`) na tych samych plikach compose;
> `./rehearsal.sh` to próba produkcji na komputerze deweloperskim. `./prod.sh backup` + kopia poza VM chroni konta i klucz katalogu.

> **Od wersji 0.2.0** serwer instaluje się jedną komendą i obsługuje programem `blopctl` ([blopctl](blopctl.md), ADR-0011):
> `curl -fsSL https://github.com/Kassek-dev/blop-launcher/releases/latest/download/install.sh | sudo sh`.
> Ta strona opisuje dotychczasowy sposób (`git clone` + `prod.sh`). **`bloppo.pl` działa już na `blopctl`** (przeprowadzka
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
| Serwer kont, hub | z podpisanego katalogu (`authServer`, `hubServer`) | to samo — `blopctl pack` bierze adresy z domeny (`.env` → `scripts/pack.sh`) |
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

### Serwer: te same pliki, trzy tryby

| | `./dev.sh` | `./rehearsal.sh` | `./prod.sh` |
|---|---|---|---|
| Plik env | `.env.dev` (w repo) | `.env.rehearsal` (w repo) | `.env` (tylko na VM, w `.gitignore`) |
| Compose | `compose.yaml` + `compose.dev.yaml` | `compose.yaml` | `compose.yaml` |
| Domena / TLS | `*.localhost`, lokalne CA | `*.prod.localhost`, lokalne CA | `DOMAIN`, Let's Encrypt |
| Dane | `data/` | `data-rehearsal/`, projekt `blop-rehearsal` | `data/` |
| Dodatki | serwer gry, seed, smoke | — | — |

Gdy porty 80/443 zajmuje już inne proxy z TLS (np. systemowy Caddy z innymi stronami), `.env` dostaje `BEHIND_PROXY=127.0.0.1:8480`:
`prod.sh` dołącza `compose.proxy.yaml` i Caddy Blop serwuje zwykłe HTTP pod tym adresem ([server-setup-guide](server-setup-guide.md), wariant C).

`compose.yaml` przyjmuje `DATA_DIR` (wszystko, co warte kopii) i `HUB_USER` (właściciel `DATA_DIR/hub`). Dev i próba używają
portów 80/443 — przed próbą `./dev.sh down` (dane zostają), potem `./dev.sh up`. CI uruchamia próbę po teście dev-stacku.

### Pierwsze wdrożenie (VM na Proxmoxie)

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

`./prod.sh backup` zatrzymuje Drasla i hub na kilka sekund (spójne pliki SQLite; Caddy dalej serwuje paczki), pakuje
`drasl/ hub/ secrets/ packs-src/ public/` i `.env` do `backups/blop-<data>.tar.gz` (prawa 600) i zostawia 14 ostatnich (`BACKUP_KEEP`).
Kopia zawiera **klucz podpisu katalogu** — jego utrata oznacza nowe wydanie launchera z nowym kluczem dla wszystkich graczy.

- Codziennie (crontab admina): `30 4 * * * cd ~/blop-launcher/server && ./prod.sh backup >> backups/backup.log 2>&1`
- 🧑 Kopia poza VM: np. Proxmox Backup Server dla całej VM i/lub `rsync`/`rclone` folderu `backups/` na inny dysk lub chmurę
  (szyfrowanie po stronie klienta — w środku jest klucz).
- Odtworzenie: `./prod.sh restore backups/blop-….tar.gz` (stare dane odkłada do `data.before-restore-…`). Sprawdzone w próbie:
  skasowanie całego `data-rehearsal/` → restore → gracz loguje się, katalog ma ten sam klucz.
- Certyfikaty Caddy (wolumen `caddy-data`) nie są w kopii — Caddy pobierze nowe.

### Aktualizacja serwera

`./prod.sh update` = `git pull --ff-only`, odświeżenie konfiguracji Drasla, `pull` przypiętych obrazów (Caddy, Drasl),
przebudowa huba, restart (`pb`/`keygen` budują `blopctl` przez cargo albo biorą `BLOPCTL_BIN`). Dane zostają. Przed większą zmianą: `./prod.sh backup`.

### Przeniesienie na inny serwer

Pierwsze wdrożenie (2026-12-12) stoi tymczasowo na publicznym VPS właściciela (`bloppo.pl`, za systemowym Caddy — `BEHIND_PROXY`);
docelowo stack trafi na inny serwer. Dopóki domena i klucz katalogu się nie zmieniają, **launchery graczy niczego nie zauważą**
(adres katalogu i klucz są w wydaniu, konta i znajomi są w kopii):

1. Nowy serwer: kroki 1–5 z [server-setup-guide](server-setup-guide.md) (system, Docker, repo, `.env` z tą samą `DOMAIN`;
   `BEHIND_PROXY` tylko jeśli tam też stoi inne proxy).
2. Stary serwer: `./prod.sh backup` → skopiuj archiwum na nowy (`scp`).
3. Nowy serwer: `./prod.sh restore <plik>` (odtwarza konta, hub, klucz katalogu, paczki).
4. Przełącz ruch: rekordy DNS `auth.`/`packs.`/`hub.` albo `reverse_proxy` w zewnętrznym proxy na nowy adres; poczekaj na certyfikaty
   (`./prod.sh status`).
5. Stary serwer: `./prod.sh down` (dane zostaw kilka dni jako zapas); serwer gry — `AUTH_URL` bez zmian.

Między kopią a przełączeniem nowe rejestracje i zmiany skinów na starym serwerze przepadną — rób to wieczorem, z ogłoszeniem.

### Codzienna praca admina

| Zadanie | Polecenie |
|---------|-----------|
| Nowa wersja paczki | `./prod.sh pb update <id>` / `pb add <id> modrinth:<slug>` → `./prod.sh pb release <id>` |
| Ogłoszenie dla graczy (F-34) | `./prod.sh pb announce add "Restart o 20:00" --important --days 1` (`--pack <id>` = przy paczce); `pb announce list`, `pb announce remove <id>` |
| Zgłoszenia awarii (F-26) | `./prod.sh reports`, `./prod.sh report BLOP-XXXX-XXXX` |
| Logi | `./prod.sh logs [caddy|drasl|hub]` |
| Stan | `./prod.sh status` |

## Wpływ na launcher

- Rozwój nowych funkcji odbywa się na dev-stacku bez zmian w procesie wydań; nowa usługa serwerowa = nowy serwis w `compose.yaml`
  + (jeśli launcher musi ją znaleźć) pole w podpisanym katalogu, jak `hubServer`.
- `npm run app` (w `app/`) uruchamia wersję deweloperską z osobnym identyfikatorem i danymi; testy `blop://` — `BLOP_DEV_DEEPLINK=1 npm run app`.

## Otwarte pytania

- [ ] 🧑 Gdzie trzymać kopie poza VM (PBS, drugi dysk, chmura)?
- [ ] Monitoring dostępności (np. Uptime Kuma lub zewnętrzny ping) — po becie.
- [ ] Automatyczne `prod.sh update` po wydaniu — na razie ręcznie (świadoma aktualizacja serwera).

## Powiązane

- [server-setup-guide](server-setup-guide.md) — instrukcja krok po kroku od czystego Ubuntu Server.
- [vps-server](vps-server.md), [ci-release](ci-release.md), [ADR-0007](../01-project/decisions/ADR-0007.md),
  [ADR-0009](../01-project/decisions/ADR-0009.md), [ADR-0006](../01-project/decisions/ADR-0006.md),
  [ADR-0008](../01-project/decisions/ADR-0008.md), [self-update](../04-launcher/self-update.md), [pack-builder](pack-builder.md)
