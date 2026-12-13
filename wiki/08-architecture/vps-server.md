---
id: vps-server
title: Serwer VPS — hosting paczek i narzędzie admina
category: architecture
status: draft
updated: 2026-12-13
depends_on: [modpack-manifest, ADR-0007]
related: [server-setup-guide, architecture-overview, curseforge-api, mc-auth-offline, drasl-auth-server, pack-builder, ADR-0005, ADR-0006]
sources: []
---

# Serwer VPS — hosting paczek i narzędzie admina

> **TL;DR:** „VPS” = maszyna wirtualna na **Proxmoxie w domu** właściciela, dostępna z internetu przez **WireGuard**.
> `server/compose.yaml`: **Caddy** (TLS, `packs.` i `auth.`), **Drasl** (konta Blop) i **blop-hub**; paczki publikuje **`blopctl pack`** (do 0.4.x kontener pack-buildera).
> Serwer gry działa osobno. Lokalnie ten sam stack w `compose.dev.yaml` (R-19).

## Kontekst

Realizuje [R-05](../01-project/requirements.md) i [R-19](../01-project/requirements.md). Topologię ustalono w [ADR-0007](../01-project/decisions/ADR-0007.md),
format publikowanych plików w [ADR-0006](../01-project/decisions/ADR-0006.md).

## Szczegóły

### Topologia produkcyjna
```mermaid
flowchart LR
  P[Gracz: Blop Launcher] -->|HTTPS 443| E[Publiczny punkt wejścia]
  E -->|WireGuard, TCP 80/443 bez terminacji TLS| VM
  subgraph VM[VM na Proxmoxie: Docker]
    C[Caddy TLS] --> PUB[(public/: catalog, manifesty, pliki)]
    C --> D[Drasl]
    B[blopctl pack - na żądanie] --> PUB
  end
  G[Serwer gry MC + authlib-injector] -->|hasJoined| C
  P -->|gra, TCP 25565| G
```

### Folder `server/` w repo
```
server/
  compose.yaml                # caddy, drasl, hub (paczki: blopctl pack / scripts/pack.sh)
  hub/                        # blop-hub (ADR-0009): znajomi, obecność, zgłoszenia awarii
  compose.dev.yaml            # dev: + minecraft (itzg), seed; domeny *.localhost, wewnętrzne CA Caddy
  .env.example                # DOMAIN, ACME_EMAIL, DRASL_*; bez sekretów
  caddy/Caddyfile             # auth.{$DOMAIN} → drasl:25585 ; packs.{$DOMAIN} → file_server /srv/public
  compose.proxy.yaml          # tryb za innym proxy z TLS (BEHIND_PROXY w .env): Caddy na zwykłym HTTP, ten sam Caddyfile
  drasl/config.toml.tmpl      # BaseURL, RequireInvite, rate limit, AllowSkins
  game/                       # przykład serwera gry: compose + authlib-injector (także dev)
  seed/seed.ts                # dev: admin, kod zaproszenia, przykładowy serwer
  data/                       # (gitignore) drasl/, public/, packs-src/, secrets/
```

### Dane na serwerze (`server/data/`)
```
packs-src/<id>/               # źródło admina (zalecane osobne prywatne repo lub kopia zapasowa)
  pack.toml  pack.lock.json  icon.png  banner.webp  files/  overrides/  NOTES.md
public/                       # serwowane jako https://packs.<domena>/
  catalog.json  catalog.json.sig
  packs/<id>/icon.png  banner.webp
  packs/<id>/<version>/manifest.json
  packs/<id>/<version>/overrides/...
  packs/<id>/files/<plik-direct>.jar
secrets/                      # (0600) catalog-signing.key (Ed25519), curseforge.key
drasl/                        # baza SQLite Drasla, skiny
```

### Caddy
- `packs.<domena>`: `file_server`; `Cache-Control: no-cache` + `ETag` dla `catalog.json(.sig)`,
  `max-age=31536000, immutable` dla `packs/*/<version>/*` i plików modów; CORS niepotrzebny (Tauri pobiera z Rusta).
- `auth.<domena>`: `reverse_proxy drasl:25585`.
- Certyfikaty Let's Encrypt (HTTP-01); w dev `tls internal`.

### Drasl (konfiguracja startowa)
`BaseURL = https://auth.<domena>`, `[RegistrationUsernamePassword.CreateNewPlayer] Allow = true, RequireInvite = true`,
`DefaultAdmins = ["<nick właściciela>"]`, `RateLimit` domyślny, `AllowSkins = true`, `AllowTextureFromURL = false`.
OIDC Microsoft — po MVP (spike). API: rejestracja `POST /drasl/api/v3/users` (publiczna z kodem), zaproszenia `POST /drasl/api/v3/invites` (admin).

### Serwer gry (osobna maszyna)
Pełna kontrola nad startem. Wymagane: `-javaagent:authlib-injector.jar=https://auth.<domena>/authlib-injector`, `online-mode=true`,
`enforce-secure-profile=false`. Mody serwera: w MVP ręcznie lub przez `itzg` z listą Modrinth; po MVP `pack-builder export-server`.

### blop-hub (po MVP, [ADR-0009](../01-project/decisions/ADR-0009.md))
- Usługa `hub` (`server/hub/`, Node 24 + `node:sqlite`, bez zależności npm) pod `hub.<domena>`; dane w `data/hub/`
  (`hub.sqlite` + `reports/*.txt.gz`, w kopii zapasowej). Uwierzytelnienie: token Drasla gracza, sprawdzany w Draslu (`drasl:25585`, cache 60 s, wylogowanie go czyści).
- API `v1`: `me` (widoczność), `presence` (heartbeat 60 s, offline po 150 s), `friends` (+ `requests`, accept/decline/remove),
  `online`, `reports` (≤ 1 MB logu + crash report, 5/h na gracza, 30 dni).
- Admin: `./dev.sh reports` / `./dev.sh report <KOD>`; produkcja: `./prod.sh reports` / `./prod.sh report <KOD>`.
- Launcher znajduje hub przez pole `hubServer` podpisanego katalogu (pack-builder: `PB_HUB_URL`).

### Lokalny stack (dev, R-19) — zrobione w M0
`server/dev.sh` = `docker compose --env-file .env.dev -f compose.yaml -f compose.dev.yaml`; opis w [server/README](../../server/README.md).
- `DOMAIN=localhost` → `auth.localhost`, `packs.localhost`; Caddy dla nazw `*.localhost` sam używa lokalnego CA (ten sam Caddyfile co na produkcji).
- `./dev.sh seed` zakłada admina kodem z logów Drasla i tworzy kod zaproszenia; `./dev.sh smoke` testuje rejestrację, Yggdrasil, join/hasJoined i nagłówki `packs.` (też w CI).
- Profil `game`: `game/compose.yaml` (itzg + authlib-injector 1.2.8 z przypiętym sha256) przez `extends`; w sieci Dockera
  aliasy `auth.localhost`/`packs.localhost` → Caddy, usługa `truststore` dokłada CA Caddy do magazynu Javy (Drasl przekierowuje authlib-injector na `BaseURL`).
- Konfiguracja Drasla renderowana z `drasl/config.toml.tmpl` przez `scripts/init.sh` (Drasl nie czyta zmiennych środowiskowych).

## Wpływ na launcher

- Adres katalogu z konfiguracji builda: `BLOP_CATALOG_URL` (np. `https://packs.<domena>/catalog.json`); adres Drasla przychodzi w katalogu (`authServer`).
- Brak dostępu do serwera → gra na zainstalowanej wersji z ostrzeżeniem.

## Otwarte pytania

- [x] Domena i Docker → **mamy**; produkcja na Proxmoxie w domu przez WireGuard, TLS w Caddy (ADR-0007, 2026-12-11).
- [x] System i reverse proxy → VM na Proxmoxie (rekomendacja Debian 13), Caddy przejmuje 80/443 przez tunel (2026-12-11).
- [x] Serwer gry → **osobna maszyna z pełną kontrolą** (2026-12-11).
- [x] Format źródła paczki → **własny `pack.toml` + lockfile** ([pack-builder](pack-builder.md), 2026-12-11).
- [x] Publiczny punkt wejścia → **tymczasowo** stack działa na publicznym VPS właściciela za jego systemowym Caddy (`BEHIND_PROXY`, `compose.proxy.yaml`, domena `bloppo.pl`); docelowo inny serwer — przeniesienie wg [deployment](deployment.md) „Przeniesienie na inny serwer” (decyzja właściciela, 2026-12-12).

- [x] Serwer gry → `blopctl game`, serwer na paczkę, na tej samej lub osobnej maszynie — [ADR-0012](../01-project/decisions/ADR-0012.md) (2026-12-12).
- [x] Instalacja i zarządzanie → instalator jedną komendą + program `blopctl` w Rust (usługi w Dockerze, układ `/etc/blop`, `/var/lib/blop`), wspólna wersja z launcherem (tag `v*`), obrazy w GHCR — [ADR-0011](../01-project/decisions/ADR-0011.md) (2026-12-12); wdrożenie w toku, do tego czasu `prod.sh`.

## Powiązane

- [Manifest paczki](../03-modding/modpack-manifest.md), [ADR-0006](../01-project/decisions/ADR-0006.md) — co publikujemy.
- [pack-builder](pack-builder.md) — jak publikujemy; [server-setup-guide](server-setup-guide.md) — wdrożenie krok po kroku.
- [Architektura](architecture-overview.md), [ADR-0007](../01-project/decisions/ADR-0007.md), [ADR-0005](../01-project/decisions/ADR-0005.md).
- [CurseForge API](../03-modding/curseforge-api.md) — klucz API na serwerze.
- [Drasl](../02-minecraft/drasl-auth-server.md), [Konto offline](../02-minecraft/mc-auth-offline.md).
