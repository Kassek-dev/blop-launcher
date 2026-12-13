---
id: pack-builder
title: Narzędzie admina paczek (blopctl pack, dawniej pack-builder)
category: architecture
status: draft
updated: 2026-12-13
depends_on: [modpack-manifest, ADR-0006]
related: [blopctl, vps-server, modrinth-api, curseforge-api, modpack-formats, ADR-0005]
sources: []
---

# Narzędzie admina paczek (blopctl pack, dawniej pack-builder)

> **TL;DR:** `blopctl pack …` / `blopctl announce …` (Rust, `server/blopctl/src/pack/`). Admin edytuje `pack.toml`, a `release`
> rozwiązuje wersje (Modrinth), zapisuje `pack.lock.json`, generuje manifest z changelogiem, podbija `serial` i podpisuje katalog — atomowo.
> Lokalnie: `server/dev.sh pack …` (i `prod.sh pb …`) przez `server/scripts/pack.sh`. Do 0.4.x było to osobne CLI w TypeScript
> (`tools/pack-builder/`, obraz `blop-pack-builder`) — usunięte 2026-12-13 po przeniesieniu 1:1 (decyzja właściciela).

## Kontekst

Decyzje: CLI w TS ([ADR-0005](../01-project/decisions/ADR-0005.md)), przepisane do `blopctl` ([ADR-0011](../01-project/decisions/ADR-0011.md) p. 12, 0.5.0), własny `pack.toml` (2026-12-11), podpis katalogu ([ADR-0006](../01-project/decisions/ADR-0006.md)),
klucz CurseForge tylko na serwerze; mody CF bez zgody na dystrybucję → zamiennik z Modrinth lub pominięcie.

## Szczegóły

### Pliki wejściowe
- `packs-src/<id>/pack.toml` — schemat `schemas/pack-source.schema.json`, przykład `schemas/examples/pack.toml`.
- `pack.lock.json` — rozwiązane wersje: dla każdego moda `projectId`, `versionId/fileId`, `url`, `hashes`, `size`, zależności (generowany, commitowany z paczką).
- `overrides/` — configi; `files/` — jary `direct`; `NOTES.md` — opcjonalna notatka do następnego wydania.

### Komendy
| Komenda | Działanie |
|---------|-----------|
| `init <id>` | szkielet paczki (pack.toml, ikona zastępcza) |
| `add <źródło:id> [--optional] [--path shaderpacks/] [--server-only \| --client-only]` | dopisuje mod (np. `add modrinth:sodium`; `cf:` — jeszcze nie, wymaga klucza API), rozwiązuje wymagane zależności; strona z Modrinth albo z flagi (ADR-0012) |
| `remove <id>` | usuwa mod |
| `update [id] [--all]` | odświeża `latest` w lockfile (loader `latest`: Fabric — najnowszy stabilny z meta; NeoForge — najnowszy bez `-beta` z Mavena dla prefiksu wersji MC, od M4) |
| `check` | walidacja pack.toml, zgodność MC/loader, dostępność plików (CF `allowModDistribution`), duplikaty, konflikty zależności |
| `diff` | różnica lockfile vs ostatnie wydanie (podgląd changelogu) |
| `release [--major\|--minor\|--patch] [--note "…"] [--no-announce]` | build + publikacja (poniżej); domyślnie dodaje ogłoszenie „Nowa wersja …” przy paczce na 7 dni (F-34) |
| `announce add "<tekst>" [--en "…"] [--pack <id>] [--important] [--url https://…] [--days N \| --until 2026-12-31]` | ogłoszenie w launcherze (F-34): bez `--pack` na ekranie Start, z `--pack` przy paczce; od razu ponownie podpisuje katalog |
| `announce list` / `announce remove <id>` | lista ogłoszeń / zdjęcie ogłoszenia (ponowny podpis katalogu) |
| `keygen` | nowa para Ed25519 → `secrets/catalog-signing.key` + klucz publiczny/`keyId` do wbudowania w launcher |
| `verify` | weryfikuje `public/` (podpis, sha256, schematy, dostępność URL-i) |
| `rollback <id> <version>` | (po MVP) publikuje stan starej wersji jako nową |

### `release` krok po kroku
1. `check` musi przejść; rozwiązanie wersji → nowy `pack.lock.json`.
2. Changelog: automatycznie `added/updated/removed` z różnicy lockfile + `--note`/`NOTES.md`; dołączany do historii (ostatnie 10).
3. Hashowanie overrides i plików `direct` (sha1 + sha512), kopiowanie do `public/packs/<id>/<version>/`.
4. Manifest → walidacja schematem → `public/packs/<id>/<version>/manifest.json`.
5. Ogłoszenia: auto-ogłoszenie nowej wersji (zastępuje poprzednie tej paczki; `--no-announce` wyłącza), wygasłe usuwane
   z `packs-src/announcements.json` i z katalogu (najwyżej 20 aktywnych).
6. Nowy `catalog.json` (`serial + 1`, `announcements`, sha256 manifestu, `installSize`) → podpis → zapis `catalog.json.tmp` + `.sig.tmp` → `rename` (najpierw `.sig`, potem katalog; launcher toleruje chwilową niezgodność ponowieniem).
7. Podbicie `version` w `pack.toml`, wpis do logu wydań.

### Rozwiązywanie źródeł
- **Modrinth**: `GET /v2/project/{id|slug}/version?loaders=["fabric"]&game_versions=["1.21.4"]` → najnowsza `release` (fallback `beta` z flagą `--allow-beta`); plik `primary`; hashe z API.
- **CurseForge**: `GET /v1/mods/{id}/files?gameVersion=…&modLoaderType=…` z `x-api-key`; jeśli `downloadUrl == null` (dystrybucja zablokowana) → błąd z podpowiedzią zamiennika z Modrinth (wyszukiwanie po nazwie).
- **Zależności**: wymagane (`required`) dodawane automatycznie z adnotacją; opcjonalne tylko jako sugestia.
- **Strona (0.3, ADR-0012)**: lockfile zapisuje stronę z Modrinth (`client_side`/`server_side = unsupported` → `server`/`client`; paczki zasobów i shadery → `client`); `side` w `pack.toml` (`client` | `server` | `both`) ją nadpisuje. Stare lockfile bez strony: `release` dociąga ją z Modrinth. Mody `server` → `serverFiles[]`, `client` → `files[]` z `side: "client"`; folder `server-overrides/` → `serverOverrides[]`. Zależności moda tylko-serwerowego dostają `side = "server"`.

### Uruchamianie
- Serwer z `blopctl`: `sudo blopctl pack release survival-2027` — `blopctl` uruchamia sam siebie jako uid 1000
  (zmienna `BLOPCTL_PACK_ENV` z folderami `/var/lib/blop/{packs-src,public,secrets}` i adresami z domeny) — prawa,
  jakie miał kontener; symlink w `packs-src` nie daje zapisu jako root. `icon`/`banner` działają w procesie roota
  z odczytem i zapisem jako uid 1000 (`packimg`).
- Dev-stack i stare wdrożenie: `server/scripts/pack.sh <data> <domena> pack|announce …` buduje `blopctl` (cargo, albo
  `BLOPCTL_BIN`) i ustawia tę samą zmienną dla folderu danych; `./dev.sh pack …`, `./dev.sh announce …`, `./prod.sh pb …`.

### Stan implementacji
- Moduły (`server/blopctl/src/pack/`): `source` (pack.toml + edycje tekstowe z komentarzami), `lock`, `modrinth`,
  `minecraft` (Java, wersje loaderów), `release`, `announce`, `sign` (Ed25519, klucz PKCS#8 PEM — ten sam format, co
  pisał Node), `verify`, `schema` (crate `jsonschema`, schematy z `schemas/` wbudowane w binarkę), `commands`.
- Działają: `list`, `init`, `add` (Modrinth z wymaganymi zależnościami, `direct:`), `remove`, `set-server`, `update`,
  `release`, `verify`, `keygen`, `icon`, `banner`; `announce add|list|remove`. `check`, `diff`, `rollback` — po MVP
  (`release` waliduje schematy i po publikacji uruchamia `verify`).
- `add` dopisuje blok `[[mods]]` na końcu `pack.toml` (komentarze zostają), `remove` usuwa blok z komentarzem nad nim.
- `pack.lock.json`: `{lockVersion, minecraft, loader, javaMajor, mods: [{key, spec, name, versionNumber, path, source, url, hashes, size, side}]}`;
  `key` = `modrinth:<slug>` / `direct:<plik>`. Wpis jest ponownie rozwiązywany, gdy zmieni się `version`, MC lub loader albo przy `update`.
- `releases/<wersja>.lock.json` — migawka lockfile każdego wydania; changelog = różnica z migawką poprzedniego wydania
  (added/updated/removed, zmiana MC/loadera i minimalnego RAM-u) + notatka (`--note` albo `NOTES.md`, przenoszony do `releases/<wersja>.notes.md`).
- Wydanie: pliki wersji powstają w `packs/<id>/<wersja>.tmp/` i są przenoszone jednym `rename`; opublikowana wersja jest niezmienna (ponowny release tej samej wersji = błąd).
  Pliki `direct` leżą wspólnie w `packs/<id>/files/<nazwa>` — zmiana treści przy tej samej nazwie jest błędem (cache `immutable`).
- Wersja: domyślnie `--patch`; `0.0.0` (po `init`) → `1.0.0`. Polityka overrides: ostatnia pasująca reguła wygrywa.
- `java.major` z version JSON Mojanga (nadpisanie: `[jvm] java_major`); `loader.version = "latest"`: Fabric — najnowszy
  stabilny z meta, NeoForge — najnowszy bez `-beta` dla prefiksu MC, Forge — promos (recommended → latest).
- Przeniesienie z TS sprawdzone 2026-12-13 na prawdziwym Modrinth: wydania na przemian Rust → TS → Rust na tym samym
  stanie, każde zweryfikowane drugą implementacją (podpis, sumy, schematy); te same pola manifestu i katalogu.
  Przykłady w `schemas/examples/` (katalog z podpisem) powstały w TS i są testem zgodności w `blopctl`.

## Wpływ na launcher

- Launcher nie rozwiązuje wersji — dostaje gotowe `url` + `hashes` ([architecture-overview](architecture-overview.md)).
- Changelog i opisy przychodzą gotowe do wyświetlenia (PL/EN).

## Otwarte pytania

- [ ] `export-server` — generowanie zestawu modów dla serwera gry z tego samego `pack.toml` (po MVP).
- [ ] Panel www dla admina (po MVP, opcjonalnie).
- [x] Wersja TS po przeniesieniu do `blopctl` → **usunięta**, dev-stack na `blopctl pack` (właściciel, 2026-12-13).
- [ ] Źródła CurseForge (`cf:`) — wymagają klucza API na serwerze (nie było ich też w TS).

## Powiązane

- [Manifest paczki](../03-modding/modpack-manifest.md), [ADR-0006](../01-project/decisions/ADR-0006.md) — format wyjścia.
- [blopctl](blopctl.md) — program serwera; [Serwer VPS](vps-server.md) — gdzie działa.
- [Modrinth API](../03-modding/modrinth-api.md), [CurseForge API](../03-modding/curseforge-api.md), [Formaty paczek](../03-modding/modpack-formats.md).
- [ADR-0005](../01-project/decisions/ADR-0005.md).
