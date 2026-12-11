---
id: vps-server
title: Serwer VPS — hosting paczek i narzędzie admina
category: architecture
status: stub
updated: 2026-12-11
depends_on: [modpack-manifest]
related: [architecture-overview, curseforge-api, mc-auth-offline]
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

## Wpływ na launcher

- Launcher potrzebuje tylko HTTPS GET — brak backendu aplikacyjnego w MVP.
- Cache: nagłówki `ETag`/`Cache-Control` dla manifestów.

## Otwarte pytania

- [ ] Domena i HTTPS na VPS — jest?
- [ ] Jaki system na VPS, jaki serwer www jest już używany?
- [ ] Czy serwer gry MC działa na tym samym VPS?
- [ ] Format źródła paczki (`pack.toml`) — inspiracja: packwiz.

## Powiązane

- [Manifest paczki](../03-modding/modpack-manifest.md) — co generujemy.
- [Architektura](architecture-overview.md) — miejsce VPS w systemie.
- [CurseForge API](../03-modding/curseforge-api.md) — klucz API na VPS.
- [Konto offline](../02-minecraft/mc-auth-offline.md) — ewentualny serwer Yggdrasil.
