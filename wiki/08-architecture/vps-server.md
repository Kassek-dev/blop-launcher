---
id: vps-server
title: Serwer VPS — hosting paczek i narzędzie admina
category: architecture
status: stub
updated: 2026-12-11
depends_on: [modpack-manifest]
related: [architecture-overview, curseforge-api, mc-auth-offline, drasl-auth-server, ADR-0005]
sources: []
---

# Serwer VPS — hosting paczek i narzędzie admina

> **TL;DR:** VPS serwuje statycznie `catalog.json`, manifesty i pliki (HTTPS), a narzędzie admina generuje
> manifesty z listy modów (rozwiązując Modrinth/CurseForge). Szczegóły w etapie 8.

## Kontekst

Realizuje [R-05](../01-project/requirements.md). Właściciel musi móc łatwo dodać/zaktualizować mod i opublikować nową wersję paczki.

## Szczegóły

### Proponowany układ (szkic)
```
/srv/blop-launcher/
  public/                 # serwowane przez nginx/Caddy pod https://<domena>/blop/
    catalog.json
    packs/<id>/manifest.json
    packs/<id>/icon.png
    packs/<id>/files/...  # pliki "direct" i overrides
  src/packs/<id>/pack.toml   # źródło edytowane przez admina (lista modów: modrinth:sodium@latest, cf:12345 ...)
  tools/pack-builder         # CLI: pack.toml → manifest.json (+ hashe, URL-e)
  .env                       # CURSEFORGE_API_KEY, klucz podpisu manifestów
```

### Przepływ aktualizacji paczki
1. Admin edytuje `pack.toml` (lub komenda `pack-builder add modrinth:sodium`).
2. `pack-builder build` → rozwiązuje wersje zgodne z MC/loaderem, pobiera hashe, generuje `manifest.json`, podbija wersję, podpisuje.
3. Publikacja do `public/` (atomowo).

### Usługi aplikacyjne (poza statycznym hostingiem)
- **Drasl** — konta Blop ([drasl-auth-server](../02-minecraft/drasl-auth-server.md)).
- **Odbiór logów/crash reportów** ([R-17](../01-project/requirements.md)): `POST /blop/api/logs` (auth tokenem konta Blop), zapis z nickiem, paczką, wersją; odpowiedź = kod zgłoszenia. Limit rozmiaru i rate limit.
- **Status serwera gry / znajomi online** (F-19, F-21): ping serwera MC (Server List Ping) — może robić sam launcher lub endpoint na VPS (cache).

### Środowisko deweloperskie Docker (R-19, MVP)
Lokalny `docker-compose` odwzorowujący VPS, żeby całość dało się rozwijać i testować bez prawdziwego serwera
([R-19](../01-project/requirements.md), [ADR-0005](../01-project/decisions/ADR-0005.md)). Wstępny skład (do ustalenia w etapie 8):
| Usługa | Rola |
|--------|------|
| `web` (Caddy) | statyczny hosting `public/` (catalog, manifesty, pliki) + reverse proxy dla Drasl i API; lokalne HTTPS |
| `drasl` | serwer kont Blop: `RequireInvite`, admin testowy, authlib-injector API |
| `pack-builder` | CLI w Node/TS: `pack.toml` → `manifest.json` (Modrinth/CurseForge, hashe), zapis do `public/` |
| `minecraft` | testowy serwer gry (np. obraz `itzg/minecraft-server`) Fabric/NeoForge z authlib-injector → Drasl |
| (później) `api` | endpoint logów (F-26), status/znajomi online |

Wymagania: wolumeny na dane (konta, paczki), `.env.example` bez sekretów, seed danych (konto admina, kod zaproszenia, przykładowa paczka),
jedna komenda startu (`docker compose up`). Ten sam stack (z prawdziwą domeną) docelowo na VPS.

## Wpływ na launcher

- Pobieranie paczek: tylko HTTPS GET (statyczne pliki). Logi: jeden prosty endpoint POST.
- Cache: nagłówki `ETag`/`Cache-Control` dla manifestów.

## Otwarte pytania

- [x] Domena i Docker → **VPS ma domenę i Dockera** (2026-12-11): wdrażamy ten sam docker-compose, subdomeny np. `packs.`, `auth.` (Caddy + Let's Encrypt).
- [ ] Jaki system na VPS i czy działa już inny reverse proxy (porty 80/443)?
- [ ] Czy serwer gry MC działa na tym samym VPS?
- [ ] Format źródła paczki (`pack.toml`) — inspiracja: packwiz.

## Powiązane

- [Manifest paczki](../03-modding/modpack-manifest.md) — co generujemy.
- [Architektura](architecture-overview.md) — miejsce VPS w systemie.
- [CurseForge API](../03-modding/curseforge-api.md) — klucz API na VPS.
- [Konto offline](../02-minecraft/mc-auth-offline.md) — ewentualny serwer Yggdrasil.
