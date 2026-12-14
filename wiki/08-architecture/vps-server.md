---
id: vps-server
title: Serwer VPS — hosting paczek i narzędzie admina
category: architecture
status: verified
updated: 2026-12-14
depends_on: [modpack-manifest, ADR-0007]
related: [server-setup-guide, architecture-overview, curseforge-api, mc-auth-offline, drasl-auth-server, pack-builder, blopctl, game-server, deployment, ADR-0005, ADR-0006]
sources: [server/compose.yaml, server/compose.dev.yaml, server/compose.proxy.yaml, server/caddy/Caddyfile, server/drasl/config.toml.tmpl, server/dev.sh, server/hub/Dockerfile, server/blopctl/src/render.rs, https://caddyserver.com/docs/automatic-https, https://caddyserver.com/docs/caddyfile/directives/reverse_proxy, https://caddyserver.com/docs/caddyfile/options, https://github.com/unmojang/drasl/blob/v4.0.2/doc/configuration.md, https://github.com/unmojang/drasl/blob/v4.0.2/doc/usage.md]
---

# Serwer VPS — hosting paczek i narzędzie admina

> **TL;DR:** Stack serwera Blop to trzy kontenery: **Caddy** (TLS; `auth.`, `packs.`, `hub.`), **Drasl** (konta Blop)
> i **blop-hub** (znajomi, obecność, zgłoszenia, udostępnienia). Paczki publikuje **`blopctl pack`** (do 0.4.x kontener
> pack-buildera). Produkcja jest instalowana i obsługiwana przez [blopctl](blopctl.md) (generowany compose w `/var/lib/blop/`);
> `server/compose*.yaml` w repo służą dev-stackowi (`dev.sh`, R-19) i dawnemu `prod.sh`. Serwery gry — `blopctl game`
> ([game-server](game-server.md)). Produkcja `bloppo.pl` (2026-12-14): publiczny VPS aarch64 właściciela, tryb proxy za
> systemowym Caddy, rola `both` — a nie, jak zakładał [ADR-0007](../01-project/decisions/ADR-0007.md), VM na Proxmoxie w domu.

## Kontekst

Realizuje [R-05](../01-project/requirements.md) i [R-19](../01-project/requirements.md). Topologię ustalono w [ADR-0007](../01-project/decisions/ADR-0007.md),
format publikowanych plików w [ADR-0006](../01-project/decisions/ADR-0006.md), instalację i obsługę w ADR-0011 ([blopctl](blopctl.md)).

## Szczegóły

### Topologia produkcyjna

Docelowa (ADR-0007) — VM w domu za WireGuardem:

```mermaid
flowchart LR
  P[Gracz: Blop Launcher] -->|HTTPS 443| E[Publiczny punkt wejścia]
  E -->|WireGuard, TCP 80/443 bez terminacji TLS| VM
  subgraph VM[Maszyna z usługami: Docker]
    C[Caddy TLS] --> PUB[(public/: catalog, manifesty, pliki)]
    C --> D[Drasl]
    C --> H[blop-hub]
    B[blopctl pack - na żądanie] --> PUB
  end
  G[Serwer gry MC + authlib-injector] -->|hasJoined| C
  P -->|gra, TCP 25565| G
```

Obecna (TODO.md, 2026-12-14): `bloppo.pl` na publicznym VPS (aarch64); systemowy Caddy z innymi stronami trzyma 80/443
i przekazuje `auth.`/`packs.`/`hub.` na `127.0.0.1:8480` (Caddy Blop po zwykłym HTTP, `network.mode = "proxy"`); serwer gry
`initial-pack` (NeoForge 1.21.1, port 25565) na tej samej maszynie. Przeniesienie na inny serwer — [deployment](deployment.md).

### Folder `server/` w repo
```
server/
  compose.yaml                # caddy, drasl, hub — dla dev.sh / prod.sh / rehearsal.sh (blopctl generuje własny)
  compose.dev.yaml            # dev: aliasy *.localhost w sieci Dockera, port Drasla 127.0.0.1:25585, profil game (itzg + authlib + truststore)
  compose.proxy.yaml          # prod.sh za innym proxy z TLS (BEHIND_PROXY w .env): Caddy na zwykłym HTTP
  .env.example                # DOMAIN, DRASL_ADMIN, opcjonalnie BEHIND_PROXY; bez sekretów (.env.dev, .env.rehearsal — w repo)
  caddy/Caddyfile             # wspólny dla dev.sh, prod.sh i blopctl (include_str!)
  drasl/config.toml.tmpl      # szablon Drasla (@DOMAIN@, @DRASL_ADMIN@) — też wkompilowany w blopctl
  hub/                        # blop-hub (ADR-0009): Node 24 (node:24-alpine), node:sqlite, bez zależności npm w runtime
  game/compose.yaml           # przykład serwera gry (itzg + authlib-injector 1.2.8, sha256) — dev-stack przez extends
  seed/                       # dev: seed.ts (admin, zaproszenie), smoke.ts (test e2e), join.ts (klient protokołu MC)
  scripts/                    # init.sh (render Drasla dla prod.sh/dev.sh), pack.sh (blopctl pack na folderze danych)
  blopctl/                    # program serwera (Rust)
  install.sh                  # instalator blopctl
  gallery/                    # gotowe skiny i peleryny do `blopctl skin|cape add`
  dev.sh, prod.sh, rehearsal.sh
  data/                       # (gitignore) drasl/, hub/, public/, packs-src/, secrets/
```

### Dane na serwerze

`blopctl`: `/var/lib/blop/` (pełny układ — [blopctl](blopctl.md) „Układ plików”); `prod.sh`/`dev.sh`: `server/data/`.
Nazwy podfolderów są te same, więc kopie przenoszą się między nimi.
```
packs-src/<id>/               # źródło admina
  pack.toml  pack.lock.json  icon.png  banner.webp  files/  overrides/  server-overrides/  releases/  NOTES.md
packs-src/announcements.json
public/                       # serwowane jako https://packs.<domena>/
  catalog.json  catalog.json.sig
  capes/index.json  capes/<id>.png  skins/index.json  skins/<id>.png
  packs/<id>/icon.png  banner.webp
  packs/<id>/<version>/manifest.json
  packs/<id>/<version>/overrides/...
  packs/<id>/files/<plik-direct>.jar
secrets/                      # (0700, uid 1000) catalog-signing.key (Ed25519, PKCS#8 PEM) + .pub, opcjonalnie curseforge.key
drasl/state/                  # baza SQLite Drasla, skiny (drasl/config.toml — generowany)
hub/                          # hub.sqlite, reports/, game-token
```

### Caddy (`server/caddy/Caddyfile`, obraz `caddy:2.11`)
- `packs.<domena>`: `file_server` z `/srv/public`, `encode zstd gzip`; `Cache-Control: no-cache` dla `catalog.json(.sig)`,
  `capes/index.json`, `skins/index.json`; `public, max-age=31536000, immutable` dla `packs/<id>/<X.Y.Z>/…` i `packs/<id>/files/…`.
  CORS niepotrzebny (Tauri pobiera z Rusta).
- `auth.<domena>`: `reverse_proxy drasl:25585`; `hub.<domena>`: `reverse_proxy hub:8080` z `request_body max_size 3MB`
  (zgłoszenia awarii).
- Certyfikaty: automatyczne HTTPS Caddy — Let's Encrypt przez HTTP-01 (port 80 musi być osiągalny z internetu) lub TLS-ALPN-01
  (port 443); nazwy `*.localhost` dostają certyfikat z lokalnego CA Caddy ([Automatic HTTPS](https://caddyserver.com/docs/automatic-https)) —
  dlatego dev-stack i próby używają tego samego Caddyfile.
- Za innym proxy: `SITE_SCHEME=http://` (prefiks `http://` wyłącza automatyczne HTTPS dla witryny) i
  `TRUSTED_PROXIES=private_ranges`; w opcjach globalnych `trusted_proxies static …` + `trusted_proxies_strict` (czytanie
  `X-Forwarded-For` od prawej — lewa część może pochodzić od klienta; [opcje globalne](https://caddyserver.com/docs/caddyfile/options)).
  `reverse_proxy` domyślnie przekazuje oryginalny `Host` i ustawia `X-Forwarded-For/Proto/Host`, ignorując przychodzące
  `X-Forwarded-*` spoza zaufanych proxy ([reverse_proxy](https://caddyserver.com/docs/caddyfile/directives/reverse_proxy)).

### Drasl (`server/drasl/config.toml.tmpl`, obraz `unmojang/drasl:4.0.2`)
`Domain = "auth.<domena>"`, `BaseURL = "https://auth.<domena>"`, `InstanceName`/`ApplicationOwner = "Blop"`,
`ListenAddress = "0.0.0.0:25585"`, `DefaultAdmins = ["<admin>"]`, `EnableBackgroundEffect = false`, `AllowSkins = true`,
`AllowTextureFromURL = false`, `DefaultPreferredLanguage = "pl"`,
`[RegistrationUsernamePassword.CreateNewPlayer] Allow = true, RequireInvite = true`. Reszta domyślna — m.in. `RateLimit`
(`RequestsPerSecond = 2.0`, `Burst = 60`) i `SignPublicKeys = true` ([konfiguracja Drasla 4.0.2](https://github.com/unmojang/drasl/blob/v4.0.2/doc/configuration.md)).
Drasl nie czyta konfiguracji ze zmiennych środowiskowych — plik renderuje `scripts/init.sh` (dev/prod.sh) albo `blopctl`.
Przy `RequireInvite` Drasl przy starcie wypisuje pierwsze zaproszenie na stdout ([usage](https://github.com/unmojang/drasl/blob/v4.0.2/doc/usage.md))
— z niego `seed.ts`/`blopctl setup` zakładają konto admina. API: rejestracja `POST /drasl/api/v3/users` (publiczna z kodem),
zaproszenia `POST /drasl/api/v3/invites` (admin). `blopctl` wystawia port Drasla tylko na `127.0.0.1:25585` (`network.api`).
OIDC Microsoft — po 1.0.0 (F-15/F-16).

### Serwer gry
Opis: [game-server](game-server.md) (`blopctl game`: itzg + authlib-injector, mody z manifestu przez `serverFiles`/`side`,
automatyczne aktualizacje). Wymagane: `-javaagent:authlib-injector.jar=https://auth.<domena>/authlib-injector`, `online-mode=true`,
`enforce-secure-profile=false`. `pack-builder export-server` z pierwotnego planu nie powstał — zastąpiony polami manifestu.

### blop-hub ([ADR-0009](../01-project/decisions/ADR-0009.md))
- Usługa `hub` (`server/hub/`, obraz `ghcr.io/kassek-dev/blop-hub:<wersja>`, Node 24 + `node:sqlite`, bez zależności npm,
  uid 1000) pod `hub.<domena>` (port 8080 w sieci Dockera); dane w `hub/` (`hub.sqlite` + zgłoszenia, w kopii zapasowej).
  Uwierzytelnienie: token Drasla gracza, sprawdzany w Draslu (`HUB_DRASL_URL=http://drasl:25585`, cache 60 s).
- API `v1`: `me`, `presence` (heartbeat), `friends` (+ zaproszenia), `online`, `reports`, `play-invites`, `game-servers`,
  `shares` i `proposals` (0.7.0, ADR-0017) — szczegóły tras w ADR-0009/ADR-0017.
- Admin: `blopctl reports` / `report <KOD>`, `blopctl pack proposals`; dev: `./dev.sh reports` / `report <KOD>`
  (wszystko przez `node src/cli.ts` w kontenerze huba).
- Launcher znajduje hub przez pole `hubServer` podpisanego katalogu (`blopctl pack` ustawia `https://hub.<domena>`).

### Lokalny stack (dev, R-19) — zrobione w M0
`server/dev.sh` = `docker compose --env-file .env.dev -f compose.yaml -f compose.dev.yaml`; opis w [server/README](../../server/README.md).
- `DOMAIN=localhost` → `auth.localhost`, `packs.localhost`, `hub.localhost`; Caddy dla nazw `*.localhost` sam używa lokalnego CA
  (ten sam Caddyfile co na produkcji).
- `./dev.sh seed` zakłada admina kodem z logów Drasla i tworzy kod zaproszenia; `./dev.sh smoke` testuje rejestrację, Yggdrasil,
  join/hasJoined i nagłówki `packs.` (też w CI); `./dev.sh pack|announce …` — `blopctl pack` na `server/data/`.
- Profil `game` (`./dev.sh game`): `game/compose.yaml` (itzg + authlib-injector 1.2.8 z przypiętym sha256) przez `extends`;
  w sieci Dockera aliasy `auth.localhost`/`packs.localhost`/`hub.localhost` → Caddy, usługa `truststore` dokłada CA Caddy do
  magazynu Javy (Drasl przekierowuje authlib-injector na `BaseURL`).
- Konfiguracja Drasla renderowana z `drasl/config.toml.tmpl` przez `scripts/init.sh`.

## Wpływ na launcher

- Adres katalogu z konfiguracji builda: `BLOP_CATALOG_URL` (np. `https://packs.<domena>/catalog.json`); adresy Drasla i huba
  przychodzą w katalogu (`authServer`, `hubServer`).
- Brak dostępu do serwera → gra na zainstalowanej wersji z ostrzeżeniem.
- Galerie skinów/peleryn (`capes/`, `skins/`) i katalog są bez cache (`no-cache` + ETag) — launcher może je odświeżać często;
  pliki wersji paczek są niezmienne i można je trzymać w cache bez końca.

## Otwarte pytania

- [x] Domena i Docker → **mamy**; produkcja na Proxmoxie w domu przez WireGuard, TLS w Caddy (ADR-0007, 2026-12-11).
- [x] System i reverse proxy → VM na Proxmoxie (rekomendacja Debian 13), Caddy przejmuje 80/443 przez tunel (2026-12-11).
- [x] Serwer gry → **osobna maszyna z pełną kontrolą** (2026-12-11); potem `blopctl game` na tej samej lub osobnej maszynie (ADR-0012).
- [x] Format źródła paczki → **własny `pack.toml` + lockfile** ([pack-builder](pack-builder.md), 2026-12-11).
- [x] Publiczny punkt wejścia → **tymczasowo** stack działa na publicznym VPS właściciela za jego systemowym Caddy (`bloppo.pl`, tryb proxy); docelowo inny serwer — przeniesienie wg [deployment](deployment.md) „Przeniesienie na inny serwer” (decyzja właściciela, 2026-12-12).
- [x] Serwer gry → `blopctl game`, serwer na paczkę, na tej samej lub osobnej maszynie — [ADR-0012](../01-project/decisions/ADR-0012.md) (2026-12-12).
- [x] Instalacja i zarządzanie → instalator jedną komendą + program `blopctl` w Rust — [ADR-0011](../01-project/decisions/ADR-0011.md); **wdrożone**, `bloppo.pl` na `blopctl` od 2026-12-13.
- [ ] 🧑 Czy „tymczasowy” VPS zostaje docelowym miejscem (wtedy ADR-0007 do aktualizacji), czy przeprowadzka na VM w domu nadal w planie?
- [ ] 🧑 Kopia poza VPS (`backup.remote`) — nadal nieustawiona (TODO.md pkt 1); konta, paczki i świat są na jednej maszynie.

## Powiązane

- [Manifest paczki](../03-modding/modpack-manifest.md), [ADR-0006](../01-project/decisions/ADR-0006.md) — co publikujemy.
- [pack-builder](pack-builder.md) — jak publikujemy; [blopctl](blopctl.md) — instalacja i obsługa; [game-server](game-server.md) — serwery gry.
- [server-setup-guide](server-setup-guide.md), [deployment](deployment.md) — wdrożenie (dawne `prod.sh`) i przeprowadzki.
- [Architektura](architecture-overview.md), [ADR-0007](../01-project/decisions/ADR-0007.md), [ADR-0005](../01-project/decisions/ADR-0005.md).
- [CurseForge API](../03-modding/curseforge-api.md) — klucz API na serwerze (źródła CF jeszcze niezaimplementowane).
- [Drasl](../02-minecraft/drasl-auth-server.md), [Konto offline](../02-minecraft/mc-auth-offline.md).
