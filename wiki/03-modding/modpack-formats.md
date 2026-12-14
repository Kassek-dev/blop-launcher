---
id: modpack-formats
title: Istniejące formaty paczek (.mrpack, CurseForge)
category: modding
status: draft
updated: 2026-12-14
depends_on: [modrinth-api, curseforge-api]
related: [modpack-manifest]
sources: [https://support.modrinth.com/en/articles/8802351-modrinth-modpack-format-mrpack]
---

# Istniejące formaty paczek (.mrpack, CurseForge)

> **TL;DR:** `.mrpack` (Modrinth) to zip z `modrinth.index.json` + `overrides/`; ma URL-e, hashe i podział
> client/server. CurseForge `manifest.json` ma tylko ID projektów/plików. Nasz manifest warto wzorować na `.mrpack`.

## Kontekst

Zamiast wymyślać format od zera, korzystamy z doświadczeń istniejących. Dodatkowo import `.mrpack`/CF zip
może ułatwić właścicielowi tworzenie paczek.

## Szczegóły

### Modrinth `.mrpack`
```json
{
  "formatVersion": 1,
  "game": "minecraft",
  "versionId": "1.0.0",
  "name": "Przykładowa paczka",
  "summary": "opis",
  "files": [
    {
      "path": "mods/sodium.jar",
      "hashes": { "sha1": "…", "sha512": "…" },
      "env": { "client": "required", "server": "unsupported" },
      "downloads": ["https://cdn.modrinth.com/data/…/sodium.jar"],
      "fileSize": 123456
    }
  ],
  "dependencies": { "minecraft": "1.21.1", "fabric-loader": "0.16.9" }
}
```
- Klucze `dependencies`: `minecraft`, `forge`, `neoforge`, `fabric-loader`, `quilt-loader`.
- Katalogi w zipie: `overrides/` (oba), `client-overrides/`, `server-overrides/`.
- Dozwolone domeny pobierania ograniczone (cdn.modrinth.com, github.com, raw.githubusercontent.com, gitlab.com) ⚠️ do weryfikacji.

### CurseForge `manifest.json`
```json
{
  "minecraft": { "version": "1.20.1", "modLoaders": [{ "id": "forge-47.2.0", "primary": true }] },
  "manifestType": "minecraftModpack", "manifestVersion": 1,
  "name": "…", "version": "…", "author": "…",
  "files": [{ "projectID": 238222, "fileID": 4712345, "required": true }],
  "overrides": "overrides"
}
```
Wymaga API (z kluczem), by zamienić ID na URL-e.

## Wpływ na launcher

- Nasz [manifest](modpack-manifest.md) = nadzbiór `.mrpack` (pliki z hashami, env, URL-e) + pola specyficzne
  (źródło moda, domyślne ustawienia, wersja paczki, overrides jako osobne pliki zamiast zipa).
- Narzędzie admina może importować `.mrpack` i CF zip jako punkt startowy.

## Otwarte pytania

- [x] ~~Import własnych `.mrpack` przez gracza? → **nie** ([R-16](../01-project/requirements.md), 2026-12-11); import tylko w narzędziu admina.~~
  → zmienione 2026-12-14: **tak**, w 0.8.0 (F-47) — z pliku i z Modrinth, tylko pliki z Modrinth, jako niezależna paczka lokalna;
  także w `blopctl` dla paczek serwera.

## Powiązane

- [Modrinth API](modrinth-api.md), [CurseForge API](curseforge-api.md) — skąd biorą się dane plików.
- [Manifest paczki](modpack-manifest.md) — nasz format, oparty na tych wzorcach.
