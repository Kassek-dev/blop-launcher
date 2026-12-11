---
id: curseforge-api
title: CurseForge API
category: modding
status: draft
updated: 2026-12-11
depends_on: [mod-loaders]
related: [modrinth-api, modpack-formats, modpack-manifest, vps-server]
sources: [https://docs.curseforge.com/rest-api/, https://console.curseforge.com/]
---

# CurseForge API

> **TL;DR:** API wymaga klucza (`x-api-key`) i nie każdy plik można pobrać przez API (`allowModDistribution`).
> Rekomendacja: klucz trzymać **tylko na VPS**, a do launchera wysyłać rozwiązane URL-e + hashe.

## Kontekst

Część modów istnieje tylko na CurseForge. Realizuje część [R-06](../01-project/requirements.md).

## Szczegóły

### Zasady
- Base URL: `https://api.curseforge.com`, nagłówek `x-api-key: <klucz>` (klucz z console.curseforge.com, po akceptacji ToS).
- `gameId` Minecrafta = `432`. Klasy: mody `6`, modpacki `4471` ⚠️ do weryfikacji.
- `modLoaderType`: 1=Forge, 4=Fabric, 5=Quilt, 6=NeoForge ⚠️ do weryfikacji.

### Kluczowe endpointy
| Endpoint | Użycie |
|----------|--------|
| `GET /v1/mods/{modId}` | dane moda (w tym `allowModDistribution`) |
| `GET /v1/mods/{modId}/files?gameVersion=&modLoaderType=` | lista plików |
| `GET /v1/mods/{modId}/files/{fileId}` | plik: `fileName`, `downloadUrl` (może być `null`), `hashes[]` (algo 1=sha1, 2=md5), `fileLength`, `dependencies` |
| `POST /v1/mods/files` | batch po `fileIds` |
| `GET /v1/mods/{modId}/files/{fileId}/download-url` | URL pobierania |
| `POST /v1/fingerprints` | identyfikacja plików po fingerprincie (MurmurHash2) |

### Ograniczenie dystrybucji
Gdy autor wyłączy dystrybucję przez API (`allowModDistribution=false`), `downloadUrl` jest `null`.
Opcje: (1) link dla gracza do ręcznego pobrania + wykrycie pliku w folderze Pobrane (tak robi Prism),
(2) hosting pliku na VPS — **tylko jeśli licencja moda na to pozwala**, (3) zamiennik z Modrinth.

### Klucz API w kliencie
Wbudowanie klucza w launcher ujawnia go użytkownikom ⚠️ sprawdzić warunki ToS. Bezpieczniejszy wzorzec:
VPS (narzędzie admina) rozwiązuje `downloadUrl` i hashe w czasie budowania manifestu → launcher pobiera bezpośrednio
z CDN CurseForge (`edge.forgecdn.net` / `mediafilez.forgecdn.net`) bez klucza.

## Wpływ na launcher

- W launcherze brak klucza CF; wszystkie dane CF przychodzą w manifeście.
- Obsługa wpisów „manual download required” w UI synchronizacji.
- Weryfikacja `sha1` z manifestu.

## Otwarte pytania

- [x] Klucz CurseForge → **właściciel założy; klucz tylko w pack-builderze na VPS** (2026-12-11).
- [x] Mody bez dystrybucji → **zamienniki z Modrinth albo pominięcie**; bez hostowania na VPS (2026-12-11). Pack-builder ostrzega przy takich modach.

## Powiązane

- [Loadery](mod-loaders.md) — `modLoaderType`.
- [Modrinth API](modrinth-api.md) — preferowana alternatywa.
- [Formaty paczek](modpack-formats.md) — format `manifest.json` CurseForge.
- [Manifest paczki](modpack-manifest.md) — źródło `curseforge` w naszym formacie.
- [Serwer VPS](../08-architecture/vps-server.md) — gdzie żyje klucz API.
