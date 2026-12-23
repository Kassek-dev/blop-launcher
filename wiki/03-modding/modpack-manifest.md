---
id: modpack-manifest
title: Manifest paczki Blop Launcher (format serwera)
category: modding
status: verified
updated: 2026-12-14
depends_on: [modpack-formats, mod-loaders]
related: [modrinth-api, mod-sync, instance-settings, vps-server]
sources: [https://docs.modrinth.com/api/operations/getversion/, https://minecraft.wiki/w/Client.json]
---

# Manifest paczki Blop Launcher (format serwera)

> **TL;DR:** `catalog.json` (lista paczek, **podpisana Ed25519** w `catalog.json.sig`, rosnący `serial`) wskazuje po
> sha256 na `packs/<id>/<version>/manifest.json` (wersja MC, loader, pliki z `sha1` i źródłem, overrides, RAM,
> changelog). **Format v1 przyjęty w [ADR-0006](../01-project/decisions/ADR-0006.md)**; źródło prawdy: JSON Schema w
> `schemas/` (przykłady w `schemas/examples/`) i typy serde w `app/crates/blop-core/src/packs/types.rs`.

## Kontekst

Realizuje [R-05](../01-project/requirements.md), [R-06](../01-project/requirements.md), [R-07](../01-project/requirements.md),
[R-08](../01-project/requirements.md). To kontrakt między VPS a launcherem — najważniejszy format w projekcie.

## Szczegóły

Stan sprawdzony z `schemas/{catalog,manifest,signature,common}.schema.json`, `schemas/examples/` i
`packs/{mod,types,signature}.rs`. Schematy są ścisłe (`additionalProperties: false`), a launcher przy parsowaniu
**ignoruje nieznane pola** (zgodność w przód); testy kontraktowe sprawdzają round-trip przykładów.

### Format v1 — historia zmian
Zmiany względem pierwotnego szkicu: `serial` + `authServer` w katalogu, manifest w ścieżce wersjonowanej i wskazywany
przez sha256, brak `env` i `visibility`, `memory.minMb/recommendedMb`, `hashes.sha1` wymagany, changelog strukturalny
w manifeście, teksty PL/EN. Później dodane (zgodnie wstecz, `schemaVersion` nadal 1): `hubServer` i `announcements`
w katalogu ([ADR-0009](../01-project/decisions/ADR-0009.md), F-34).

**Rozszerzenie 0.3 (serwer gry, [ADR-0012](../01-project/decisions/ADR-0012.md)):** wpis pliku może mieć
`side: "client"` (serwer gry pomija) lub `side: "server"`; nowe tablice `serverFiles[]` (format jak `files[]`) i
`serverOverrides[]` (format jak `overrides[]`) są tylko dla serwera gry — launcher ich nie pobiera.
`blop-core`: `Manifest::player_files()` (= `files[]` bez `side: "server"`) / `game_server_files()`
(= `files[]` bez `side: "client"` + `serverFiles[]`). Szczegóły: [game-server](../08-architecture/game-server.md).

### `catalog.json`
- Wymagane: `schemaVersion` (1), `serial` (rośnie przy każdej publikacji; launcher odrzuca niższy niż widziany),
  `published` (date-time), `authServer` (URL Drasl), `packs[]`.
- Opcjonalne: `hubServer` (blop-hub; brak = funkcje społeczne ukryte), `announcements[]`
  (`id`, `level`: `info`/`important`, `text`, `published` wymagane; `packId`, `url`, `until` opcjonalne).
- Wpis paczki — wymagane: `id` (`^[a-z0-9][a-z0-9-]{1,47}$` — staje się nazwą folderu), `name`, `version` (semver),
  `minecraft`, `loader`, `manifest`; opcjonalne: `summary`, `server` (`host`, `port`), `icon`, `iconItem`,
  `banner`, `installSize`, `order`. `iconItem` (od 0.9.1, F-49): wbudowana animowana ikona `przedmiot-kolor`
  (np. `sword-gold`), rysowana, gdy nie ma `icon`; starsze launchery ją pomijają (pola nieznane są ignorowane).
- **Asset** (`manifest`, `icon`, `banner`): `url` (absolutny `https://` albo względny wobec `catalog.json`),
  `sha256`, `size`. Launcher sprawdza sha256 + rozmiar i cache'uje w `<data>/cache/assets/<sha256>`.

### `catalog.json.sig`
`{ "alg": "ed25519", "keyId": "<16 hex>", "sig": "<64 B base64>" }` — podpis odłączony nad bajtami `catalog.json`;
`keyId` = pierwsze 8 bajtów sha256 surowego klucza publicznego (hex). Launcher ma wkompilowaną listę zaufanych kluczy
(`BLOP_CATALOG_PUBKEYS`, base64, rozdzielane przecinkami — rotacja kluczy).

### `manifest.json`
- Wymagane: `schemaVersion` (1), `id`, `name`, `version`, `released` (date-time), `minecraft`, `loader`
  (`type`: `fabric` | `neoforge` | `forge`, `version`), `memory` (`minMb`, `recommendedMb`, oba ≥ 1024), `files[]`.
- Opcjonalne: `description`, `java` (`major` ≥ 8 — nadpisanie `javaVersion.majorVersion` z `client.json`),
  `server` (`host`, `port` domyślnie 25565, `autoConnect` domyślnie `false`), `jvmArgs[]`, `overrides[]`,
  `serverFiles[]`, `serverOverrides[]`, `changelog[]`.
- Launcher sprawdza: sha256 + rozmiar zgodne z wpisem katalogu, `id`/`version` zgodne z wpisem, każda ścieżka
  bezpieczna (`relPath`: względna, `/`, bez `..`, `\`, `:` ani `*?"<>|`).

**Wpis pliku** (`files[]`, `serverFiles[]`): wymagane `path`, `source`, `url`, `hashes`, `size`; opcjonalne `name`,
`optional` (`default` wymagane, `description`), `side` (`client` | `server`; brak = obie strony).

**`source`** (jedno z):
- `{ "type": "modrinth", "projectId": "…", "versionId": "…", "slug"? }` — string-owe ID Modrinth,
- `{ "type": "direct" }` — plik z VPS, wgrany przez admina ([ADR-0021](../01-project/decisions/ADR-0021.md));
  `url` = `packs/<id>/files/<sha1[0..16]>/<nazwa>` (starsze wydania: `packs/<id>/files/<nazwa>`).

**`hashes`**: `sha1` wymagany (40 hex), `sha512` opcjonalny (128 hex). Modrinth podaje w
`files[].hashes` `sha1` i `sha512`; dla plików z serwera oba liczy `blopctl pack release`.

**Override** (`overrides[]`, `serverOverrides[]`): `path`, `url`, `hashes`, `size`, `policy`:
`always` (nadpisuj zawsze) · `if-unmodified` (tylko gdy gracz nie zmienił pliku) · `once` (tylko przy pierwszej instalacji).

**Changelog**: tablica, najnowsza wersja pierwsza (zalecane ok. 10 ostatnich); wpis: `version`, `date`, `items[]`
(`kind`: `added` | `updated` | `removed` | `changed`, `text`), opcjonalnie `notes`.

**Teksty lokalizowane** (`summary`, `description`, `text`, `notes`): string albo `{ "pl": "…", "en"?: "…" }`;
brak `en` → polski.

### Przykład (skrót `schemas/examples/manifest.json`)
```json
{
  "schemaVersion": 1, "id": "survival-2027", "name": "Survival 2027", "version": "1.4.0",
  "released": "2026-12-10T18:00:00Z", "minecraft": "1.21.4",
  "loader": { "type": "fabric", "version": "0.16.9" },
  "java": { "major": 21 },
  "server": { "host": "mc.example.com", "port": 25565, "autoConnect": true },
  "memory": { "minMb": 4096, "recommendedMb": 6144 },
  "jvmArgs": ["-XX:+UseG1GC"],
  "files": [{
    "path": "mods/sodium-fabric-0.6.5+mc1.21.4.jar", "name": "Sodium",
    "source": { "type": "modrinth", "projectId": "AANobbMI", "versionId": "c3YkZvne", "slug": "sodium" },
    "url": "https://cdn.modrinth.com/data/AANobbMI/versions/c3YkZvne/sodium-fabric-0.6.5%2Bmc1.21.4.jar",
    "hashes": { "sha1": "f67a53…", "sha512": "cae705…" }, "size": 494727
  }]
}
```

### Kluczowe idee
- **`source`** mówi skąd plik pochodzi (metadane, ikony, aktualizacje), **`url` + `hashes`** mówią jak go pobrać i
  zweryfikować — launcher pobiera zawsze z `url`, nie odpytuje API platform.
- **`optional`**: mody, które gracz może włączyć/wyłączyć (np. shadery, minimapa); wybór w `instance.json`.
- **`version`** paczki — semver; zmiana wersji w katalogu = przy „Graj” launcher synchronizuje.
- Łańcuch zaufania: podpis katalogu → sha256 manifestu → sha1 plików.

## Wpływ na launcher

- Weryfikacja przed jakąkolwiek zmianą plików (`packs::verify_catalog`, `packs::verify_manifest`) — bez
  walidacji JSON Schema po stronie launchera (tylko serde + własne sprawdzenia ścieżek i hashy).
- Stan zainstalowanej wersji zapisany lokalnie — [mod-sync](../04-launcher/mod-sync.md).
- Wartości domyślne → [instance-settings](../04-launcher/instance-settings.md).
- `java.major` z manifestu jest parsowane, ale **dziś nieużywane** — Java dobierana jest z `client.json` wersji
  (`loaders/*.rs` przekazują `vanilla.java`).
- `sha512` jest opcjonalny i nieweryfikowany przez launcher.
- Manifest generowany przez narzędzie admina (`blopctl pack`) — [vps-server](../08-architecture/vps-server.md).

## Otwarte pytania

- [x] Podpis → **tak**: Ed25519 nad `catalog.json`, manifesty przez sha256 w katalogu ([ADR-0006](../01-project/decisions/ADR-0006.md), 2026-12-11).
- [x] Paczki prywatne → **nie** (wszyscy widzą wszystko, 2026-12-11); pole `visibility` usuwamy z formatu.
- [x] Kanały stable/beta → **nie** na teraz (2026-12-11).
- [x] Resource packi i shadery → zwykłe pliki z `path` w `resourcepacks/` / `shaderpacks/` (2026-12-11).
- [ ] Zaimplementować `java.major` (wymuszenie wersji Javy przez admina) czy usunąć pole z kontraktu?
- [ ] `server.autoConnect` istnieje w manifeście, ale nie w `server` wpisu katalogu (`common.serverAddress`) — celowe?

## Powiązane

- [Formaty paczek](modpack-formats.md) — wzorce (.mrpack).
- [Loadery](mod-loaders.md) — pole `loader`.
- [Modrinth API](modrinth-api.md), [ADR-0021](../01-project/decisions/ADR-0021.md) — typy `source`.
- [Synchronizacja modów](../04-launcher/mod-sync.md) — jak launcher stosuje manifest.
- [Ustawienia instancji](../04-launcher/instance-settings.md) — `memory`, `jvmArgs`, `server`.
- [Serwer VPS](../08-architecture/vps-server.md) — hosting i generowanie.
- [ADR-0006](../01-project/decisions/ADR-0006.md) — decyzja o formacie v1.
