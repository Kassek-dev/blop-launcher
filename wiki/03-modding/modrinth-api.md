---
id: modrinth-api
title: Modrinth API
category: modding
status: verified
updated: 2026-12-14
depends_on: [mod-loaders]
related: [curseforge-api, modpack-formats, modpack-manifest, mod-sync]
sources: [https://docs.modrinth.com/api/, https://docs.modrinth.com/openapi.yaml]
---

# Modrinth API

> **TL;DR:** Otwarte API (`https://api.modrinth.com/v2`) bez klucza dla odczytu, pliki z hashami sha1/sha512,
> wygodne endpointy do aktualizacji po hashu. Preferowane źródło modów.

## Kontekst

Realizuje część [R-06](../01-project/requirements.md). Modrinth pozwala na bezpośrednie pobieranie plików
(CDN `cdn.modrinth.com`) i ma oficjalny format paczek `.mrpack`.

## Szczegóły

### Zasady
- Base URL: `https://api.modrinth.com/v2` (staging: `https://staging-api.modrinth.com/v2`). Odczyt **bez tokenu**
  („You do not need a token for most requests”); token tylko do zapisu i danych prywatnych.
- **Wymagany unikalny `User-Agent`** („must provide a uniquely-identifying `User-Agent` header”); generyczne
  (`okhttp/4.9.3`, domyślne reqwest) zwiększają ryzyko blokady. Zalecany format
  `github_username/project_name/1.56.0 (contact@…)` — kontakt zalecany, nie wymagany. Nasz:
  `blop-launcher/<wersja> (+https://github.com/Kassek-dev/blop-launcher)` (`blop-core::http::USER_AGENT`).
- Limit: **300 żądań/min na IP**, taki sam z tokenem i bez. Nagłówki `X-Ratelimit-Limit`, `X-Ratelimit-Remaining`,
  `X-Ratelimit-Reset` (sekundy do resetu okna); przekroczenie → `429`. Sprawdzone na żywo 2026-12-14
  (`x-ratelimit-limit: 300`).
- Wersja API w ścieżce zmienia się przy zmianach łamiących; wycofana całkowicie wersja zwraca `410`. v3 nie jest
  jeszcze „generally available” (dokumentacja opisuje v2) — zostajemy na v2.

### Kluczowe endpointy
| Endpoint | Użycie |
|----------|--------|
| `GET /project/{id\|slug}` | dane projektu (nazwa, ikona, opis) |
| `GET /project/{id\|slug}/version?loaders=["fabric"]&game_versions=["1.21.1"]` | wersje moda pasujące do paczki; parametry to **JSON-owe tablice w query** (URL-encoded); opcjonalnie `featured`, `include_changelog=false` (zalecane — mniejsza odpowiedź) |
| `GET /version/{id}` | konkretna wersja: `files[]` (`url`, `filename`, `hashes.sha1/sha512`, `size`, `primary`, `file_type`), `dependencies[]` |
| `GET /versions?ids=["…","…"]` | wiele wersji naraz (batch); `ids` wymagane |
| `GET /version_file/{hash}?algorithm=sha1` | identyfikacja pliku po hashu (`algorithm`: `sha1` \| `sha512`, domyślnie `sha1`) |
| `POST /version_files` | batch identyfikacja: body `{hashes: [...], algorithm}` → mapa hash → `Version` |
| `POST /version_files/update` | najnowsze wersje dla listy hashy: body `{hashes, algorithm, loaders, game_versions, version_types?}` (`loaders` i `game_versions` **wymagane**) → mapa hash → `Version` |
| `GET /search?query=&facets=&index=&offset=&limit=` | wyszukiwanie (narzędzie admina; od 0.6.0 panel „Dodaj zawartość” w launcherze — ADR-0015) |

### Wyszukiwanie — facety
- `facets` = JSON: tablica tablic. Elementy **w jednej** tablicy łączone OR, **osobne** tablice — AND, np.
  `[["project_type:mod"],["versions:1.21.1"],["categories:fabric"]]`.
- Operatory: `:` (= `=`), `!=`, `>=`, `>`, `<=`, `<`.
- Typowe typy: `project_type`, `all_project_types`, `categories` (**loadery są wśród kategorii**), `versions`,
  `open_source`, `environment`, `disclosure_types`; rzadziej `title`, `author`, `follows`, `project_id`, `license`,
  `downloads`, `created_timestamp`, `modified_timestamp`. `client_side`/`server_side` jako facety — **przestarzałe**,
  zastąpione `environment`.
- `index` (sortowanie): `relevance` (domyślnie), `downloads`, `follows`, `newest`, `updated`.
- `limit`: domyślnie 10, **max 100**; `offset` — przesunięcie.

### Pola istotne dla nas
- `version.dependencies[].dependency_type`: `required` | `optional` | `incompatible` | `embedded`
  (+ `version_id`, `project_id`, `file_name` — każde może być `null`).
- `files[].primary`: najwyżej jeden plik `true`; gdy żaden — „można przyjąć, że pierwszy jest główny”
  (tak robi `Version::primary_file`).
- `files[].file_type`: `null` albo `required-resource-pack` / `optional-resource-pack` (dodatkowe pliki wersji).
- Strona klient/serwer: `project.client_side` / `server_side` (`required` | `optional` | `unsupported` | `unknown`)
  są **oznaczone jako przestarzałe** — zastępuje je `environment` (projekt: lista, wersja: jedna wartość):
  `client_and_server`, `client_only`, `client_only_server_optional`, `singleplayer_only`, `server_only`,
  `server_only_client_optional`, `dedicated_server_only`, `client_or_server`, `client_or_server_prefers_both`, `unknown`.
  Dokumentacja zaleca brać `environment` z **wersji**, nie z projektu.

### Zgodność z kodem (`blop-core::modrinth`, stan 2026-12-14)
- Używane: `/search` (facety `project_type`, `versions`, `categories:<loader>`/`categories:iris`; `limit` przycinany
  do 1–100 — zgodne z dokumentacją), `/project/{id}`, `/project/{id}/version?loaders&game_versions`,
  `/version/{id}`, `/versions?ids` (paczki po 100 id — limit z naszej strony, dokumentacja go nie podaje),
  `POST /version_files/update` z `algorithm: "sha1"`.
- Klient HTTP ponawia przy `429` i `5xx` (backoff), ale nie czyta `X-Ratelimit-Reset`.
- Sortowanie w UI używa tylko `relevance`, `downloads`, `updated` (z dostępnych pięciu).

## Wpływ na launcher

- Launcher **nie musi** odpytywać API przy każdym starcie: manifest z VPS może zawierać gotowe `url` + `sha512`
  (rozwiązane wcześniej przez narzędzie admina). API potrzebne do metadanych (ikony, opisy) i opcjonalnie fallbacku.
- Pobieranie z `cdn.modrinth.com` z weryfikacją `sha512`.
- Narzędzie admina (pack builder) używa API do wyszukiwania i „bump” wersji — [architektura](../08-architecture/architecture-overview.md).
- Budżet 300 req/min na IP jest wspólny dla wszystkich graczy za jednym NAT-em (LAN party) — batchować
  (`/versions?ids`, `POST /version_files*`) i nie odpytywać API przy każdym starcie.
- Przy filtrowaniu modów klient/serwer (np. import `.mrpack`, panel „Dodaj zawartość”) nie opierać się na
  przestarzałych `client_side`/`server_side`; w `.mrpack` stronę określa `files[].env` ([formaty paczek](modpack-formats.md)).

## Otwarte pytania

- [x] Manifest przechowuje **oba**: `source` (projectId, versionId) + `url` + `hashes` (2026-12-11, [ADR-0006](../01-project/decisions/ADR-0006.md)).
- [ ] Czy klient HTTP ma respektować `X-Ratelimit-Reset` (czekać do resetu okna zamiast stałego backoffu przy `429`)?
- [ ] Czy dodać `include_changelog=false` do `GET /project/{id}/version` (mniejsze odpowiedzi; changelog i tak bierzemy z `/version/{id}`)?
- [ ] Czy panel „Dodaj zawartość” ma pokazywać/filtrować po `environment` (np. ukrywać `server_only`)?

## Powiązane

- [Loadery](mod-loaders.md) — filtrowanie po loaderze.
- [CurseForge API](curseforge-api.md) — drugie źródło.
- [Formaty paczek](modpack-formats.md) — `.mrpack`.
- [Manifest paczki](modpack-manifest.md) — jak odwołujemy się do modów Modrinth.
- [Synchronizacja modów](../04-launcher/mod-sync.md) — użycie hashy.
