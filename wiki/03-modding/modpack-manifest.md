---
id: modpack-manifest
title: Manifest paczki Blop Launcher (format serwera)
category: modding
status: draft
updated: 2026-12-11
depends_on: [modpack-formats, mod-loaders]
related: [modrinth-api, curseforge-api, mod-sync, instance-settings, vps-server]
sources: []
---

# Manifest paczki Blop Launcher (format serwera)

> **TL;DR:** `catalog.json` (lista serwerów, **podpisana Ed25519**) + `packs/<id>/<version>/manifest.json` (wersja MC, loader,
> pliki z hashami i źródłem, overrides, RAM, changelog). **Format v1 przyjęty w [ADR-0006](../01-project/decisions/ADR-0006.md)**;
> źródło prawdy: JSON Schema w `schemas/` (przykłady w `schemas/examples/`). Szkice poniżej mają wartość historyczną.

## Kontekst

Realizuje [R-05](../01-project/requirements.md), [R-06](../01-project/requirements.md), [R-07](../01-project/requirements.md),
[R-08](../01-project/requirements.md). To kontrakt między VPS a launcherem — najważniejszy format w projekcie.

## Szczegóły

### Format v1 (obowiązujący)
Zobacz [ADR-0006](../01-project/decisions/ADR-0006.md) oraz pliki `schemas/catalog.schema.json`, `schemas/manifest.schema.json`,
`schemas/signature.schema.json`. Zmiany względem szkicu: `serial` + `authServer` w katalogu, manifest w ścieżce wersjonowanej i wskazywany przez sha256,
brak `env` i `visibility`, `memory.minMb/recommendedMb`, `hashes.sha1` wymagany, changelog strukturalny w manifeście, teksty PL/EN.

**Rozszerzenie 0.3 (serwer gry, [ADR-0012](../01-project/decisions/ADR-0012.md), zgodne wstecz, `schemaVersion` 1):** wpis pliku może mieć
`side: "client"` (serwer gry pomija), nowe tablice `serverFiles[]` (format jak `files[]`) i `serverOverrides[]` (format jak
`overrides[]`, `policy: always`) są tylko dla serwera gry — launchery ≤ 0.2 ich nie znają, więc nie pobierają. `blop-core`:
`Manifest::player_files()` / `game_server_files()`. Szczegóły: [game-server](../08-architecture/game-server.md).

### `catalog.json` (szkic historyczny)
```json
{
  "schemaVersion": 1,
  "updated": "2026-12-11T12:00:00Z",
  "packs": [
    {
      "id": "survival-2027",
      "name": "Survival 2027",
      "summary": "Lekka paczka survivalowa",
      "icon": "packs/survival-2027/icon.png",
      "manifest": "packs/survival-2027/manifest.json",
      "version": "1.4.0",
      "visibility": "public"
    }
  ]
}
```

### `packs/<id>/manifest.json` (szkic historyczny)
```json
{
  "schemaVersion": 1,
  "id": "survival-2027",
  "version": "1.4.0",
  "minecraft": "1.21.1",
  "loader": { "type": "fabric", "version": "0.16.9" },
  "java": { "major": 21 },
  "defaults": {
    "memory": { "min": 2048, "max": 6144, "recommended": 6144 },
    "jvmArgs": ["-XX:+UseG1GC"],
    "server": { "address": "mc.example.com", "autoConnect": true }
  },
  "files": [
    {
      "path": "mods/sodium.jar",
      "source": { "type": "modrinth", "project": "AANobbMI", "version": "abc123" },
      "url": "https://cdn.modrinth.com/data/AANobbMI/versions/abc123/sodium.jar",
      "hashes": { "sha512": "…" },
      "size": 123456,
      "env": "client",
      "optional": false
    },
    {
      "path": "mods/some-cf-mod.jar",
      "source": { "type": "curseforge", "project": 238222, "file": 4712345 },
      "url": "https://edge.forgecdn.net/files/4712/345/some-cf-mod.jar",
      "hashes": { "sha1": "…" },
      "size": 54321
    },
    {
      "path": "mods/private-mod.jar",
      "source": { "type": "direct" },
      "url": "https://vps.example.com/packs/survival-2027/files/private-mod.jar",
      "hashes": { "sha512": "…" },
      "size": 9999
    }
  ],
  "overrides": [
    { "path": "config/sodium-options.json", "url": "…", "hashes": { "sha1": "…" }, "policy": "if-unmodified" },
    { "path": "options.txt", "url": "…", "hashes": { "sha1": "…" }, "policy": "once" }
  ],
  "changelog": "packs/survival-2027/CHANGELOG.md"
}
```

### Kluczowe idee
- **`source`** mówi skąd plik pochodzi (metadane, ikony, aktualizacje), **`url` + `hashes`** mówią jak go pobrać i zweryfikować.
- **`env`**: `client` | `server` | `both` — launcher bierze `client` i `both`.
- **`optional`**: mody, które gracz może włączyć/wyłączyć (np. shadery, minimapa).
- **`policy` overrides**: `always` (nadpisuj zawsze), `if-unmodified` (tylko gdy gracz nie zmienił), `once` (tylko przy instalacji).
- **`version`** paczki — semver; zmiana wersji = launcher proponuje aktualizację.

## Wpływ na launcher

- Parser + walidacja (JSON Schema) przed jakąkolwiek zmianą plików.
- Stan zainstalowanej wersji zapisany lokalnie — [mod-sync](../04-launcher/mod-sync.md).
- Domyślne ustawienia → [instance-settings](../04-launcher/instance-settings.md).
- Manifest generowany przez narzędzie admina na VPS — [vps-server](../08-architecture/vps-server.md).

## Otwarte pytania

- [x] Podpis → **tak**: Ed25519 nad `catalog.json`, manifesty przez sha256 w katalogu ([ADR-0006](../01-project/decisions/ADR-0006.md), 2026-12-11).
- [x] Paczki prywatne → **nie** (wszyscy widzą wszystko, 2026-12-11); pole `visibility` usuwamy z formatu.
- [x] Kanały stable/beta → **nie** na teraz (2026-12-11).
- [x] Resource packi i shadery → zwykłe pliki z `path` w `resourcepacks/` / `shaderpacks/` (2026-12-11).

## Powiązane

- [Formaty paczek](modpack-formats.md) — wzorce (.mrpack, CF).
- [Loadery](mod-loaders.md) — pole `loader`.
- [Modrinth API](modrinth-api.md), [CurseForge API](curseforge-api.md) — typy `source`.
- [Synchronizacja modów](../04-launcher/mod-sync.md) — jak launcher stosuje manifest.
- [Ustawienia instancji](../04-launcher/instance-settings.md) — `defaults`.
- [Serwer VPS](../08-architecture/vps-server.md) — hosting i generowanie.
- [ADR-0006](../01-project/decisions/ADR-0006.md) — decyzja o formacie v1.
