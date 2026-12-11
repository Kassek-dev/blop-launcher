# server/ — stack serwera Blop

Caddy (HTTPS dla `auth.` i `packs.`) + Drasl (konta Blop) + pack-builder na żądanie — [ADR-0007](../wiki/01-project/decisions/ADR-0007.md),
opis: [wiki/08-architecture/vps-server.md](../wiki/08-architecture/vps-server.md).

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

```bash
cp .env.example .env          # DOMAIN, DRASL_ADMIN
scripts/init.sh .env          # data/, konfiguracja Drasla z szablonu, data/secrets (0700)
docker compose up -d          # Caddy pobiera certyfikaty Let's Encrypt (HTTP-01) — porty 80/443 muszą dochodzić do VM
docker compose run --rm --user "$(id -u):$(id -g)" pack-builder keygen
```
Pierwsze konto admina: Drasl wypisuje w logach link z zaproszeniem (`docker compose logs drasl`) — zarejestruj się nim jako `DRASL_ADMIN`.
Serwer gry na osobnej maszynie: [game/compose.yaml](game/compose.yaml) z `AUTH_URL=https://auth.<domena>/authlib-injector`.
