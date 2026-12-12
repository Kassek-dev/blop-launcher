# server/ — stack serwera Blop

Caddy (HTTPS dla `auth.` i `packs.`) + Drasl (konta Blop) + pack-builder na żądanie — [ADR-0007](../wiki/01-project/decisions/ADR-0007.md),
opis: [wiki/08-architecture/vps-server.md](../wiki/08-architecture/vps-server.md).

## Produkcja: `blopctl` (od 0.2.0)

Instalacja na serwerze: `curl -fsSL https://github.com/Kassek-dev/blop-launcher/releases/latest/download/install.sh | sudo sh`
— kreator, potem `blopctl status | doctor | invite create | pack … | backup | update` ([blopctl](../wiki/08-architecture/blopctl.md)).
Kod: `server/blopctl/` (Rust), instalator: `server/install.sh`. Próba lokalna bez roota i obok dev-stacku:

```bash
cd server/blopctl && cargo build
docker build -f ../hub/Dockerfile -t blop-hub:trial ../.. && docker build -f ../../tools/pack-builder/Dockerfile -t blop-pack-builder:trial ../..
export BLOP_ROOT=/tmp/blop-trial BLOP_PROJECT=blop-trial BLOP_ADMIN_PASSWORD=trial-pass-123
target/debug/blopctl setup --yes --domain trial.localhost --mode proxy --listen 127.0.0.1:8481 --api 127.0.0.1:25587 \
  --hub-image blop-hub:trial --pack-builder-image blop-pack-builder:trial --no-pull
target/debug/blopctl status;  target/debug/blopctl uninstall --purge --yes
```

`prod.sh` (poniżej) obsługuje dotychczasowe instalacje do czasu przeprowadzki.

## Development (wszystko lokalnie, bez domeny i VM)

Wymagania: Docker z Compose, Node ≥ 24.

```bash
cd server
./dev.sh up        # Caddy + Drasl → https://auth.localhost, https://packs.localhost (lokalne CA Caddy)
./dev.sh seed      # konto admina (blopadmin) + kod zaproszenia → data/dev-seed.json
./dev.sh smoke     # test end-to-end: rejestracja z kodem, Yggdrasil, join/hasJoined, packs
./dev.sh game      # + testowy serwer MC (Fabric 1.21.4, authlib-injector) na localhost:25565
./dev.sh invite    # nowy link rejestracyjny (kod zaproszenia) do testów launchera
./dev.sh ca        # eksport lokalnego CA Caddy → data/caddy-root.crt (curl --cacert, HTTP launchera) i data/dev-truststore.p12 (Java gry);
                   # debugowa aplikacja używa ich automatycznie (BLOP_EXTRA_CA_FILE / BLOP_JAVA_TRUSTSTORE)
./dev.sh down      # stop;  ./dev.sh reset — stop i usunięcie data/ oraz wolumenów
```

Publikacja testowego serwera (pack-builder domyślnie pisze do `server/data/`):
```bash
cd tools/pack-builder && npm ci
npm run pb -- keygen
npm run pb -- init moj-serwer
npm run pb -- add moj-serwer modrinth:sodium
npm run pb -- release moj-serwer
```

Uwagi:
- Uruchomienie `./dev.sh game` oznacza akceptację [EULA Minecrafta](https://aka.ms/MinecraftEULA) (`EULA=TRUE` w `game/compose.yaml`).
- W sieci Dockera `auth.localhost`/`packs.localhost` to aliasy Caddy, a Java serwera gry ufa lokalnemu CA (usługa `truststore`) —
  serwer gry łączy się z Draslem tak jak na produkcji, przez HTTPS (Drasl przekierowuje authlib-injector na swój `BaseURL`).
- `data/` jest w `.gitignore`: baza Drasla, klucz podpisu katalogu (`data/secrets/`), opublikowane pliki.

## Produkcja (VM na Proxmoxie)

Pełna instrukcja, kopie zapasowe i różnice dev/produkcja: [wiki/08-architecture/deployment.md](../wiki/08-architecture/deployment.md).

```bash
cp .env.example .env          # DOMAIN, DRASL_ADMIN; BEHIND_PROXY gdy 80/443 zajmuje inne proxy (compose.proxy.yaml)
./prod.sh init && ./prod.sh up   # Caddy pobiera certyfikaty Let's Encrypt — porty 80/443 muszą dochodzić do VM
./prod.sh admin               # link do rejestracji konta admina (z logu Drasla)
./prod.sh keygen              # klucz katalogu (raz) → BLOP_CATALOG_PUBKEYS w GitHub
./prod.sh pb release <id>     # publikacja paczki
./prod.sh backup              # kopia data/ + .env → backups/ (codziennie z crona, kopiuj poza VM)
./prod.sh update              # git pull + przebudowa + restart
```

## Próba produkcji na komputerze deweloperskim

`./dev.sh down && ./rehearsal.sh init && ./rehearsal.sh up` — produkcyjny `compose.yaml` i `prod.sh` na `*.prod.localhost`,
własne `data-rehearsal/`; wszystkie polecenia `prod.sh` działają przez `./rehearsal.sh …`. Sprzątanie: `./rehearsal.sh clean`, potem `./dev.sh up`.
