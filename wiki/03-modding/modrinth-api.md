---
id: modrinth-api
title: Modrinth API
category: modding
status: draft
updated: 2026-12-13
depends_on: [mod-loaders]
related: [curseforge-api, modpack-formats, modpack-manifest, mod-sync]
sources: [https://docs.modrinth.com/api/]
---

# Modrinth API

> **TL;DR:** Otwarte API (`https://api.modrinth.com/v2`) bez klucza dla odczytu, pliki z hashami sha1/sha512,
> wygodne endpointy do aktualizacji po hashu. Preferowane źródło modów.

## Kontekst

Realizuje część [R-06](../01-project/requirements.md). Modrinth pozwala na bezpośrednie pobieranie plików
(CDN `cdn.modrinth.com`) i ma oficjalny format paczek `.mrpack`.

## Szczegóły

### Zasady
- Base URL: `https://api.modrinth.com/v2` (staging: `https://staging-api.modrinth.com/v2`).
- **Wymagany unikalny `User-Agent`**, np. `blop-launcher/0.1.0 (github.com/Kassek-dev/blop-launcher)`.
- Limit: ~300 żądań/min na IP (nagłówki `X-Ratelimit-*`) ⚠️ do weryfikacji.

### Kluczowe endpointy
| Endpoint | Użycie |
|----------|--------|
| `GET /project/{id\|slug}` | dane projektu (nazwa, ikona, opis) |
| `GET /project/{id}/version?loaders=["fabric"]&game_versions=["1.21.1"]` | wersje moda pasujące do paczki |
| `GET /version/{id}` | konkretna wersja: `files[]` (`url`, `filename`, `hashes.sha1/sha512`, `size`, `primary`), `dependencies[]` |
| `GET /versions?ids=[...]` | wiele wersji naraz (batch) |
| `GET /version_file/{hash}?algorithm=sha1` | identyfikacja pliku po hashu |
| `POST /version_files` | batch identyfikacja po hashach |
| `POST /version_files/update` | najnowsze wersje dla listy hashy (z filtrami loader/game_versions) |
| `GET /search?query=&facets=` | wyszukiwanie (narzędzie admina; od 0.6.0 panel „Dodaj zawartość” w launcherze — ADR-0015) |

### Pola istotne dla nas
- `version.dependencies[].dependency_type`: `required` | `optional` | `incompatible` | `embedded`.
- `project.client_side` / `server_side`: `required` | `optional` | `unsupported` — do filtrowania modów serwerowych.

## Wpływ na launcher

- Launcher **nie musi** odpytywać API przy każdym starcie: manifest z VPS może zawierać gotowe `url` + `sha512`
  (rozwiązane wcześniej przez narzędzie admina). API potrzebne do metadanych (ikony, opisy) i opcjonalnie fallbacku.
- Pobieranie z `cdn.modrinth.com` z weryfikacją `sha512`.
- Narzędzie admina (pack builder) używa API do wyszukiwania i „bump” wersji — [architektura](../08-architecture/architecture-overview.md).

## Otwarte pytania

- [x] Manifest przechowuje **oba**: `source` (projectId, versionId) + `url` + `hashes` (2026-12-11, [ADR-0006](../01-project/decisions/ADR-0006.md)).

## Powiązane

- [Loadery](mod-loaders.md) — filtrowanie po loaderze.
- [CurseForge API](curseforge-api.md) — drugie źródło.
- [Formaty paczek](modpack-formats.md) — `.mrpack`.
- [Manifest paczki](modpack-manifest.md) — jak odwołujemy się do modów Modrinth.
- [Synchronizacja modów](../04-launcher/mod-sync.md) — użycie hashy.
