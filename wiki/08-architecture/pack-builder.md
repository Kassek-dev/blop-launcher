---
id: pack-builder
title: Narzędzie admina pack-builder
category: architecture
status: draft
updated: 2026-12-11
depends_on: [modpack-manifest, ADR-0006]
related: [vps-server, modrinth-api, curseforge-api, modpack-formats, ADR-0005]
sources: []
---

# Narzędzie admina pack-builder

> **TL;DR:** CLI w TypeScript/Node (`tools/pack-builder/`, obraz Dockera). Admin edytuje `pack.toml`, a `pack-builder release`
> rozwiązuje wersje (Modrinth/CurseForge), zapisuje `pack.lock.json`, generuje manifest z changelogiem, podbija `serial` i podpisuje katalog — atomowo.

## Kontekst

Decyzje: CLI w TS ([ADR-0005](../01-project/decisions/ADR-0005.md)), własny `pack.toml` (2026-12-11), podpis katalogu ([ADR-0006](../01-project/decisions/ADR-0006.md)),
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
| `add <źródło:id> [--optional] [--path shaderpacks/]` | dopisuje mod (np. `add modrinth:sodium`, `add cf:238222`), rozwiązuje wymagane zależności |
| `remove <id>` | usuwa mod |
| `update [id] [--all]` | odświeża `latest` w lockfile |
| `check` | walidacja pack.toml, zgodność MC/loader, dostępność plików (CF `allowModDistribution`), duplikaty, konflikty zależności |
| `diff` | różnica lockfile vs ostatnie wydanie (podgląd changelogu) |
| `release [--major\|--minor\|--patch] [--note "…"]` | build + publikacja (poniżej) |
| `keygen` | nowa para Ed25519 → `secrets/catalog-signing.key` + klucz publiczny/`keyId` do wbudowania w launcher |
| `verify` | weryfikuje `public/` (podpis, sha256, schematy, dostępność URL-i) |
| `rollback <id> <version>` | (po MVP) publikuje stan starej wersji jako nową |

### `release` krok po kroku
1. `check` musi przejść; rozwiązanie wersji → nowy `pack.lock.json`.
2. Changelog: automatycznie `added/updated/removed` z różnicy lockfile + `--note`/`NOTES.md`; dołączany do historii (ostatnie 10).
3. Hashowanie overrides i plików `direct` (sha1 + sha512), kopiowanie do `public/packs/<id>/<version>/`.
4. Manifest → walidacja schematem → `public/packs/<id>/<version>/manifest.json`.
5. Nowy `catalog.json` (`serial + 1`, sha256 manifestu, `installSize`) → podpis → zapis `catalog.json.tmp` + `.sig.tmp` → `rename` (najpierw `.sig`, potem katalog; launcher toleruje chwilową niezgodność ponowieniem).
6. Podbicie `version` w `pack.toml`, wpis do logu wydań.

### Rozwiązywanie źródeł
- **Modrinth**: `GET /v2/project/{id|slug}/version?loaders=["fabric"]&game_versions=["1.21.4"]` → najnowsza `release` (fallback `beta` z flagą `--allow-beta`); plik `primary`; hashe z API.
- **CurseForge**: `GET /v1/mods/{id}/files?gameVersion=…&modLoaderType=…` z `x-api-key`; jeśli `downloadUrl == null` (dystrybucja zablokowana) → błąd z podpowiedzią zamiennika z Modrinth (wyszukiwanie po nazwie).
- **Zależności**: wymagane (`required`) dodawane automatycznie z adnotacją; opcjonalne tylko jako sugestia.
- Pliki tylko klienta/serwera: Modrinth `client_side/server_side`; mody serwerowe pomijane w manifeście klienta.

### Uruchamianie
`docker compose run --rm pack-builder release survival-2027` (wolumeny: `packs-src`, `public`, `secrets`); lokalnie `npm run pb -- …`.
Struktura: `src/cli.ts` (commander), `src/sources/{modrinth,curseforge,direct}.ts`, `src/lock.ts`, `src/manifest.ts`, `src/catalog.ts`, `src/sign.ts` (Node `crypto` Ed25519),
`src/schema.ts` (ajv + `schemas/`), testy `vitest` z nagranymi odpowiedziami API.

## Wpływ na launcher

- Launcher nie rozwiązuje wersji — dostaje gotowe `url` + `hashes` ([architecture-overview](architecture-overview.md)).
- Changelog i opisy przychodzą gotowe do wyświetlenia (PL/EN).

## Otwarte pytania

- [ ] `export-server` — generowanie zestawu modów dla serwera gry z tego samego `pack.toml` (po MVP).
- [ ] Panel www dla admina (po MVP, opcjonalnie).

## Powiązane

- [Manifest paczki](../03-modding/modpack-manifest.md), [ADR-0006](../01-project/decisions/ADR-0006.md) — format wyjścia.
- [Serwer VPS](vps-server.md) — gdzie działa.
- [Modrinth API](../03-modding/modrinth-api.md), [CurseForge API](../03-modding/curseforge-api.md), [Formaty paczek](../03-modding/modpack-formats.md).
- [ADR-0005](../01-project/decisions/ADR-0005.md).
