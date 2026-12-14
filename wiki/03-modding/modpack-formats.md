---
id: modpack-formats
title: Istniejące formaty paczek (.mrpack, CurseForge)
category: modding
status: verified
updated: 2026-12-14
depends_on: [modrinth-api, curseforge-api]
related: [modpack-manifest]
sources: [https://support.modrinth.com/en/articles/8802351-modrinth-modpack-format-mrpack, https://github.com/modrinth/code/blob/main/apps/labrinth/src/models/v3/pack.rs, https://github.com/modrinth/code/blob/main/apps/labrinth/src/validate/modpack.rs, https://github.com/modrinth/code/blob/main/apps/labrinth/.env.local, https://github.com/modrinth/code/blob/main/packages/path-util/src/lib.rs, https://github.com/modrinth/code/blob/main/packages/app-lib/src/api/pack/install_mrpack.rs, https://github.com/PrismLauncher/PrismLauncher/blob/develop/launcher/modplatform/modrinth/ModrinthInstanceCreationTask.cpp, https://github.com/PrismLauncher/PrismLauncher/blob/develop/launcher/modplatform/flame/PackManifest.cpp, https://docs.curseforge.com/rest-api/]
---

# Istniejące formaty paczek (.mrpack, CurseForge)

> **TL;DR:** `.mrpack` (Modrinth) to zip z `modrinth.index.json` + `overrides/` (+ `client-overrides/`,
> `server-overrides/`); ma URL-e, hashe sha1+sha512 i podział client/server (`env`). Ścieżki muszą zostać w katalogu
> instancji. Lista dozwolonych domen dotyczy **wysyłki na Modrinth**, a nie launchera — launcher sam decyduje, komu ufa
> (my: tylko `cdn.modrinth.com`, ADR-0018). CurseForge `manifest.json` ma tylko ID projektów/plików.

## Kontekst

Zamiast wymyślać format od zera, korzystamy z doświadczeń istniejących. Dodatkowo import `.mrpack`/CF zip
może ułatwić właścicielowi tworzenie paczek. Od 0.8.0 launcher i `blopctl` importują `.mrpack`
([ADR-0018](../01-project/decisions/ADR-0018.md)) — dlatego reguły bezpieczeństwa (ścieżki, domeny) są tu kluczowe.

## Szczegóły

### Modrinth `.mrpack` — kontener
- Zip z rozszerzeniem `.mrpack`, MIME `application/x-modrinth-modpack+zip`.
- Metadane w `modrinth.index.json` w **korzeniu** zipa, kodowanie **UTF-8** (MUST).

### `modrinth.index.json`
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

| Pole | Reguła (spec) | Walidacja Modrinth przy wysyłce (labrinth) |
|------|---------------|--------------------------------------------|
| `formatVersion` | liczba; obecnie `1` | `i32` (Prism odrzuca ≠ 1) |
| `game` | jedyna wartość `minecraft` | inna → błąd |
| `versionId` | unikalny identyfikator wersji paczki | 1–512 znaków |
| `name` | nazwa | 1–512 znaków |
| `summary` | opcjonalne | ≤ 2048 znaków |
| `files[]` | pliki do pobrania | pusta lista dozwolona tylko gdy są `overrides/` |
| `files[].hashes` | **MUST** zawierać `sha1` i `sha512`; inne opcjonalne, zwykle ignorowane | brak któregoś → odrzucenie |
| `files[].env` | opcjonalne `{client, server}`; wartości tylko `required` \| `optional` \| `unsupported` | |
| `files[].downloads` | tablica URL-i **HTTPS**; bez niezakodowanych spacji/znaków niedozwolonych w RFC 3986 | URL musi się parsować i być identyczny po normalizacji; domena z białej listy |
| `files[].fileSize` | liczba bajtów (głównie do pasków postępu) | `u32` |
| `dependencies` | ID → wersja | w labrinth enum 5 kluczy (nieznany klucz nie przejdzie wysyłki) |

### `files[].path` — reguły ścieżek
- Ścieżka **względna do katalogu instancji** (`mods/MyMod.jar` → `.minecraft/mods/MyMod.jar`).
- Spec (Danger): przy imporcie zipa upewnić się, że ścieżka nie wychodzi poza katalog instancji — **nie może zawierać
  `..`** ani **zaczynać się od nazwy dysku**: `[A-Z]:/`, `[A-Z]:\`, `/`, `\`. Pliki wysłane na Modrinth są pod tym
  kątem walidowane automatycznie.
- Faktyczna walidacja Modrinth (`SafeRelativeUtf8UnixPathBuf`, używana w labrinth i w Modrinth App, także dla wpisów
  `overrides/`): ścieżka niepusta, w stylu uniksowym, każdy segment „normalny” (dopuszczalne `.`), **zakaz `..`,
  `/` na początku, prefiksów Windows, znaku `\` w segmentach i zarezerwowanych nazw urządzeń Windows** (`CON`, `PRN`,
  `AUX`, `NUL`, `COM1–9`, `LPT1–9`, `CONIN$`, `CONOUT$`, bez względu na wielkość liter, także z rozszerzeniem: `nul.txt`).
- Prism zamienia `\` na `/` w `path` (tolerancja), Modrinth App odrzuca. Bezpieczniej odrzucać.

### `files[].env` — strony
- `server` = **serwer dedykowany**; plik oznaczony jako tylko-serwerowy nie powinien trafić do klienta (mimo że klient
  ma serwer logiczny).
- `env` pominięte = plik dla obu stron.
- Spec zaleca okno wyboru dla plików `optional`.
- Praktyka klientów: Modrinth App pomija pliki z `client: unsupported`, `optional` instaluje (TODO „prompt user”);
  Prism pomija `unsupported`, a `optional` pokazuje w oknie wyboru (`OptionalModDialog`).

### `files[].downloads` — dozwolone domeny
- Spec: przy **wysyłce na Modrinth** dozwolone są tylko URL-e z domen: `cdn.modrinth.com`, `github.com`,
  `raw.githubusercontent.com`, `gitlab.com`. Inne platformy implementujące spec **SHOULD** mieć własną białą listę.
- Labrinth sprawdza **dokładną domenę** (`url.domain()`, bez subdomen) wobec zmiennej `WHITELISTED_MODPACK_DOMAINS`;
  w repo (`.env.local`, konfiguracja deweloperska) to tylko `cdn.modrinth.com`, `github.com`,
  `raw.githubusercontent.com` — wartość produkcyjna nie jest publiczna; spec dodatkowo wymienia `gitlab.com`.
- **Spec nie nakłada białej listy na launchery.** Modrinth App pobiera z URL-i z `downloads` po kolei (weryfikacja
  sha1/sha512), bez sprawdzania domeny; Prism przy pliku spoza `cdn.modrinth.com` (lub nie-HTTPS) pokazuje ostrzeżenie
  „untrusted mods” dla źródeł niezaufanych (pliki `.mrpack` z dysku).
- Przekierowania HTTP 3xx **MUST** być obsługiwane („rozsądna liczba”, zalecane min. 3) — GitHub releases przekierowuje
  na `objects.githubusercontent.com`.

### `dependencies`
- Klucze: `minecraft`, `forge`, `neoforge`, `fabric-loader`, `quilt-loader`. Ostrzeżenie w spec: Modrinth może dodać
  nowe ID w dowolnej chwili — aplikacja musi to obsłużyć.
- Wartości to gołe wersje (`"forge": "40.1.0"` — wersja Forge bez prefiksu MC).

### Overrides
- `overrides/` (opcjonalny) — zawartość kopiowana do **korzenia** katalogu instancji.
- `server-overrides/` — nakładany **po** `overrides/` (nadpisuje), tylko przy instalacji serwera.
- `client-overrides/` — jak wyżej, tylko na kliencie.
- Oba foldery stron opcjonalne. Kolejność: `overrides/` → `client-overrides/` | `server-overrides/`.
- Labrinth przy wysyłce wylicza jary/zipy w `overrides/mods`, `client-overrides/mods`, `server-overrides/mods`,
  `overrides/resourcepacks`, `server-overrides/resourcepacks`, `overrides/shaderpacks`,
  `client-overrides/shaderpacks` (pliki dołączone wprost — do kontroli uprawnień).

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
- `files[]` zawiera tylko `projectID` + `fileID` (+ `required`); bez URL-i i hashy — **wymaga API z kluczem**
  ([CurseForge API](curseforge-api.md)), by zamienić ID na URL-e i hashe; pliki z `allowModDistribution=false` nie mają
  `downloadUrl`.
- `modLoaders[].id` w formacie `<loader>-<wersja>` (`forge-47.2.0`, `neoforge-…`, `fabric-…`).
- Struktura `manifest.json` **nie jest opisana** w dokumentacji CurseForge REST API (sprawdzone 2026-12-14); źródłem
  jest implementacja Prism (`flame/PackManifest.cpp`): wymagane `manifestType == "minecraftModpack"`,
  `manifestVersion` (Prism akceptuje tylko `1`), `minecraft.version`, `modLoaders[].id`; `files[].projectID` +
  `fileID` wymagane, `required` domyślnie `true`; `overrides` domyślnie `"overrides"`; opcjonalnie
  `minecraft.recommendedRam`.

## Wpływ na launcher

- Nasz [manifest](modpack-manifest.md) = nadzbiór `.mrpack` (pliki z hashami, env, URL-e) + pola specyficzne
  (źródło moda, domyślne ustawienia, wersja paczki, overrides jako osobne pliki zamiast zipa).
- Narzędzie admina może importować `.mrpack` i CF zip jako punkt startowy.
- Import `.mrpack` (0.8.0, `blop-core::mrpack`) — zgodność z powyższym (stan kodu 2026-12-14):
  - `formatVersion` ≠ 1 lub `game` ≠ `minecraft` → odrzucenie (zgodnie z Prism);
  - `files[].path` przez `packs::check_rel_path` (zakaz `..`, `.`, pustych segmentów, `/` na początku, `\`, `:` —
    co pokrywa też `C:/`), a i tak przyjmowane tylko pliki wprost w `mods/`, `resourcepacks/`, `shaderpacks/`;
  - overrides przez `safe_rel` (tylko segmenty `Normal`/`.`, zakaz `\` i NUL) + limity rozmiaru; jary pomijane;
  - **biała lista = tylko `cdn.modrinth.com`** (prefiks `https://cdn.modrinth.com/`), węższa niż Modrinth — świadoma
    decyzja ADR-0018; pozostałe pozycje (np. `github.com`) pomijane z ostrzeżeniem;
  - `env` brak → obie strony `required`; `unsupported` → pomijane dla tej strony; `optional` → instalowane
    (jak Modrinth App, bez okna wyboru);
  - kolejność overrides: `overrides/` → `client-overrides/` (launcher) / `server-overrides/` (`blopctl`) — zgodnie ze spec;
  - różnice wobec spec: `sha512` nie jest wymagane (brak/niepoprawny → tylko sha1), nieznany klucz `dependencies`
    (w tym `quilt-loader`) → błąd „nieobsługiwany loader” zamiast zignorowania; nie sprawdzamy zarezerwowanych nazw
    Windows (`CON`, `NUL.txt`…) ani w `path`, ani w overrides.

## Otwarte pytania

- [x] ~~Import własnych `.mrpack` przez gracza? → **nie** ([R-16](../01-project/requirements.md), 2026-12-11); import tylko w narzędziu admina.~~
  → zmienione 2026-12-14: **tak**, w 0.8.0 (F-47) — z pliku i z Modrinth, tylko pliki z Modrinth, jako niezależna paczka lokalna;
  także w `blopctl` dla paczek serwera.
- [ ] Czy odrzucać zarezerwowane nazwy urządzeń Windows (`CON`, `NUL`, `COM1`…, też z rozszerzeniem) w `files[].path`
  i w overrides, jak Modrinth App? (dziś przejdą; na Windows zapis takiego pliku się nie uda lub trafi w urządzenie).
- [ ] Brak `sha512` w pozycji: akceptować (dziś) czy traktować `.mrpack` jako niezgodny ze spec?
- [ ] Nieznany klucz w `dependencies` (spec: „obsłuż nowe ID”): odrzucać cały import (dziś) czy ignorować klucze
  niebędące loaderami? (`quilt-loader` i tak poza zakresem.)
- [ ] Pliki `optional` w `.mrpack`: instalować domyślnie (dziś), pominąć, czy pokazać wybór jak Prism?
- [ ] Czy `blopctl import-mrpack` ma akceptować też `github.com`/`raw.githubusercontent.com` (biała lista Modrinth), czy
  zostaje tylko `cdn.modrinth.com` jak w launcherze?

## Powiązane

- [Modrinth API](modrinth-api.md), [CurseForge API](curseforge-api.md) — skąd biorą się dane plików.
- [Manifest paczki](modpack-manifest.md) — nasz format, oparty na tych wzorcach.
