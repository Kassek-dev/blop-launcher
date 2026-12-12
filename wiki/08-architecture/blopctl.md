---
id: blopctl
title: blopctl — instalator i program zarządzania serwerem
category: architecture
status: draft
updated: 2026-12-12
depends_on: [ADR-0011, vps-server, deployment]
related: [pack-builder, server-setup-guide, ci-release, drasl-auth-server, ADR-0009, ADR-0010, app-structure]
sources: []
---

# blopctl — instalator i program zarządzania serwerem

> **TL;DR:** `blopctl` to jedna binarka w Rust (crate `server/blopctl`), która instaluje i obsługuje serwer Blop:
> kreator `setup`, usługi w Dockerze z generowanym compose, `blop.service` w systemd, konfiguracja `/etc/blop/blop.toml`,
> dane `/var/lib/blop/`. Wersja 0.2.0 zastępuje `prod.sh` (instalacja, status, doctor, update, zaproszenia, gracze, kopie);
> przepisanie pack-buildera i serwer gry — 0.3.0.

## Kontekst

[ADR-0011](../01-project/decisions/ADR-0011.md) zastępuje ręczne wdrożenie ([server-setup-guide](server-setup-guide.md),
`prod.sh`) instalatorem i programem zarządzania. Ta strona opisuje, jak `blopctl` jest zbudowany, zanim powstanie kod.

## Szczegóły

### Wersje i wydania

**Jedna wersja dla całego projektu** (rekomendacja, do potwierdzenia przez właściciela — zmienia pkt 1 ADR-0011):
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

Przywracanie: `blopctl setup --restore <kopia.tar.gz>` — ten sam kreator, ale dane i klucze z kopii (przeprowadzka `bloppo.pl`;
format kopii z `prod.sh backup` też wczytywany).

### Układ plików

| Ścieżka | Zawartość | Prawa |
|---------|-----------|-------|
| `/usr/local/bin/blopctl` | program | 0755 root |
| `/etc/blop/blop.toml` | konfiguracja (poniżej) | 0644 root |
| `/etc/blop/secrets/` | `catalog-signing.key`, `admin.token`, `curseforge.key` | 0700 root |
| `/var/lib/blop/compose.yaml` | **generowany** przez `blopctl` (nagłówek „nie edytuj”) | 0644 |
| `/var/lib/blop/{drasl,hub,packs,public,caddy}/` | dane usług (`packs/<id>/pack.toml`, `overrides/`, `announcements.json`) | właściciel wg usługi |
| `/var/backups/blop/` | kopie `blop-<data>.tar.gz` | 0700 root |
| `/etc/systemd/system/blop.service`, `blop-backup.{service,timer}` | jednostki | |
| `/etc/bash_completion.d/blopctl`, `/usr/share/zsh/site-functions/_blopctl`, `/usr/share/man/man1/blopctl.1` | podpowiadanie, man | |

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
| `setup [--restore FILE] [--answers FILE]` | kreator (wyżej) |
| `status` | usługi (kontenery, zdrowie), adresy, wersja + „dostępna X.Y.Z”, ostatnia kopia, liczba graczy/paczek |
| `start` / `stop` / `restart [usługa]` | przez `systemctl` (`blop.service` uruchamia `docker compose up`) |
| `logs [usługa] [-f] [-n N]` | logi kontenerów |
| `doctor [--fix]` | DNS (IP, Cloudflare proxy), porty, certyfikaty (ważność), dostęp z zewnątrz (zapytanie do własnych adresów), dysk, wiek kopii, wersje obrazów, prawa do `secrets/`; każdy problem z podpowiedzią |
| `update [--check] [--to X.Y.Z]` | pobiera nową binarkę (weryfikacja jak instalator), pokazuje listę zmian, kopia → nowe obrazy → restart → `doctor`; przy błędzie powrót do poprzedniej wersji |
| `invite create [--uses N]` / `invite list` / `invite revoke <kod>` | zaproszenia przez API Drasla (link `blop://` + www) |
| `user list` / `user ban <nick>` / `user unban` / `user reset-password <nick>` / `user delete <nick>` | gracze (API Drasla) |
| `backup [--remote]` / `backup list` / `restore <plik>` | kopie (spójne: zatrzymanie Drasla na czas kopii bazy, jak `prod.sh backup`) |
| `pack …`, `announce …`, `keygen` | 0.2.0: przekazywane do obecnego pack-buildera (obraz `blop-pack-builder`); 0.3.0: natywnie w Rust |
| `reports [N]` / `report <KOD>` | zgłoszenia awarii (hub) |
| `config get/set`, `completions <shell>`, `self-verify`, `version` | |

Później (0.3.0+): `pack` natywnie, `game setup|start|stop|console|sync`, panel www (`blopctl web` / usługa).

### Budowa programu

- Crate **`server/blopctl`** — osobny workspace (`server/Cargo.toml`), zależność ścieżką od `blop-core`.
- `blop-core` zyskuje feature `client` (domyślny) dla zależności tylko-launcherowych (`keyring` — D-Bus na serwerze zbędny);
  `blopctl` używa `default-features = false` (podpisy, typy katalogu, klient HTTP, Modrinth od 0.3.0).
- Biblioteki: `clap` (+ `clap_complete`, `clap_mangen`), `inquire` (pytania), `toml`, `reqwest` (rustls), `ed25519-dalek`.
  Docker przez CLI `docker compose` (bez demona API w Rust — prościej, te same komunikaty błędów).
- Komunikaty po polsku i angielsku wg `LANG` (jak launcher).
- Kod `compose.yaml`, `Caddyfile`, `config.toml` Drasla — szablony wkompilowane (`include_str!`) i wypełniane z `blop.toml`;
  `server/compose*.yaml` z repo zostają dla `dev.sh` i porównywane w teście z wygenerowanym (żeby się nie rozjechały).

### Testy i CI

- Jednostkowe: generowanie compose/Caddyfile/Drasla dla obu trybów sieci, parsowanie `blop.toml`, migracje wersji konfiguracji.
- CI `server-e2e`: na runnerze Ubuntu (Docker jest) `install.sh` z artefaktów tej gałęzi →
  `setup --answers` (domena `prod.localhost`, lokalne CA jak w `rehearsal.sh`) → `doctor` → `invite create` → rejestracja →
  `backup` → `restore` → `status`. Zastępuje `rehearsal.sh`.
- Wydanie: `release.yml` dodaje joby `blopctl` (musl, x86_64 + aarch64 przez `cross`), obrazy GHCR, `SHA256SUMS` + podpis.

## Wpływ na launcher

Brak zmian w kontrakcie (katalog, manifesty, hub). Jedyna zmiana po stronie launchera: wspólna wersja wydań i sekcja
„Serwer” w opisach wydań; `blop-core` dzielony na features.

## Otwarte pytania

- [ ] Jedna wersja dla launchera i serwera (tag `vX.Y.Z`) zamiast `server-v*` — rekomendacja; decyzja właściciela.
- [ ] Rejestracja admina przez API w kreatorze: potwierdzić, że Drasl 4.0.2 wypisuje kod zaproszenia przy pierwszym starcie i że `POST /drasl/api/v3/users` z `requestApiToken` daje token z uprawnieniami admina (spike).
- [ ] Ban / reset hasła / lista zaproszeń w API v3 Drasla — sprawdzić w `api.go`, co jest dostępne (spike).
- [ ] Kopia poza serwer: rclone (wiele usług chmurowych) czy tylko rsync/SSH na start.

## Powiązane

- [ADR-0011](../01-project/decisions/ADR-0011.md) — decyzje; [vps-server](vps-server.md), [deployment](deployment.md),
  [server-setup-guide](server-setup-guide.md) — obecny stack i ręczne wdrożenie, które `blopctl` zastępuje.
- [pack-builder](pack-builder.md) — przepisany jako `blopctl pack` (0.3.0); [drasl-auth-server](../02-minecraft/drasl-auth-server.md) — API zaproszeń i kont.
- [ci-release](ci-release.md) — wydania; [ADR-0009](../01-project/decisions/ADR-0009.md) — hub; [ADR-0010](../01-project/decisions/ADR-0010.md) — wspólny klient Modrinth;
  [app-structure](app-structure.md) — `blop-core`.
