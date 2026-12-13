# pack-builder — CLI admina

Buduje z `pack.toml` podpisany katalog i manifesty serwerów ([ADR-0006](../../wiki/01-project/decisions/ADR-0006.md)).
Opis i plan: [wiki/08-architecture/pack-builder.md](../../wiki/08-architecture/pack-builder.md).

```bash
npm ci
npm run pb -- --help
npm run pb -- keygen                                   # klucz Ed25519 → secrets/catalog-signing.key (+ .pub)
npm run pb -- init survival --minecraft 1.21.4        # packs-src/survival/pack.toml
npm run pb -- add survival modrinth:sodium            # + wymagane zależności (komentarz "required by …")
npm run pb -- add survival modrinth:complementary-reimagined --optional --off --description "Shadery"
npm run pb -- add survival direct:files/moj-mod-1.0.jar
npm run pb -- remove survival sodium
npm run pb -- update survival [mod…]                  # odśwież wersje w pack.lock.json
npm run pb -- release survival [--minor|--major] [--note "…"]
npm run pb -- verify                                   # podpis, sumy, schematy, pliki w public/
npm test && npm run typecheck
```

Bez kroku kompilacji: Node ≥ 24 uruchamia TypeScript bezpośrednio (type stripping).

| Zmienna | Domyślnie (dev) | Znaczenie |
|---------|-----------------|-----------|
| `PB_SRC_DIR` | `server/data/packs-src` | źródła serwerów (`<id>/pack.toml`, `pack.lock.json`, `overrides/`, `files/`, `releases/`) |
| `PB_PUBLIC_DIR` | `server/data/public` | to, co serwuje `packs.<domena>` |
| `PB_SECRETS_DIR` | `server/data/secrets` | `catalog-signing.key` (prywatny), `catalog-signing.pub` |
| `PB_PUBLIC_URL` | `https://packs.localhost` | adres bazowy plików w manifestach |
| `PB_AUTH_URL` | `https://auth.localhost` | `authServer` w katalogu |
| `PB_SCHEMAS_DIR` | `schemas/` w repo | schematy JSON do walidacji |

Loadery: `fabric`, `neoforge`, `forge` (od Minecrafta 1.12.2). `loader.version = "latest"` to najnowsza stabilna wersja
(Forge: „recommended” z `promotions_slim.json`, a gdy jej brak — „latest”); wersję Forge można podać krótko (`47.3.0`)
lub pełną (`1.20.1-47.3.0`) — do katalogu trafia krótka. Źródła CurseForge — jeszcze nie (wymagają klucza API).
