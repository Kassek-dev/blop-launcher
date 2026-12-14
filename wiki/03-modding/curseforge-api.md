---
id: curseforge-api
title: CurseForge API
category: modding
status: verified
updated: 2026-12-14
depends_on: [mod-loaders]
related: [modrinth-api, modpack-formats, modpack-manifest, vps-server]
sources: [https://docs.curseforge.com/rest-api/, https://support.curseforge.com/support/solutions/articles/9000207405, https://blog.curseforge.com/introducing-api-key-authentication-for-curseforge-file-downloads/, https://github.com/PrismLauncher/PrismLauncher/blob/develop/launcher/modplatform/flame/FlameAPI.cpp, https://github.com/PrismLauncher/PrismLauncher/blob/develop/launcher/modplatform/helpers/HashUtils.cpp]
---

# CurseForge API

> **TL;DR:** API wymaga klucza (`x-api-key`) i nie każdy plik można pobrać przez API (`allowModDistribution`).
> Klucza nie wolno udostępniać osobom trzecim, więc trzymamy go **tylko na VPS**. Od 2026 CurseForge wprowadza klucz
> także dla pobrań z CDN (`edge.forgecdn.net`) — to podważa model „launcher pobiera z CDN bez klucza”.
> Dziś źródła CF w `blopctl` są wyłączone.

## Kontekst

Część modów istnieje tylko na CurseForge. Realizuje część [R-06](../01-project/requirements.md).

## Szczegóły

### Zasady
- Base URL: `https://api.curseforge.com`, nagłówek `x-api-key: <klucz>`; klucz generowany w konsoli deweloperskiej
  CurseForge for Studios (`console.curseforge.com`) po akceptacji warunków.
- Paginacja: `pageSize` max **50**, `index + pageSize <= 10 000`.
- `gameId` Minecrafta = `432`. Klasy (`classId`): mody `6`, resourcepacki `12`, modpacki `4471`, datapacki `6945`.
  Dokumentacja tych liczb nie podaje (zwraca je `GET /v1/games` i `GET /v1/categories?gameId=432&classesOnly=true`) —
  wartości z kodu Prism (`FlameAPI.cpp`).
- `ModLoaderType` (dokumentacja): `0`=Any, `1`=Forge, `2`=Cauldron, `3`=LiteLoader, `4`=Fabric, `5`=Quilt, `6`=NeoForge.
- `HashAlgo`: `1`=Sha1, `2`=Md5 (brak sha512 — porównujemy sha1).
- `FileRelationType` (zależności pliku): `1`=EmbeddedLibrary, `2`=OptionalDependency, `3`=RequiredDependency, `4`=Tool,
  `5`=Incompatible, `6`=Include. `FileReleaseType`: `1`=Release, `2`=Beta, `3`=Alpha.

### Kluczowe endpointy
| Endpoint | Użycie |
|----------|--------|
| `GET /v1/mods/search?gameId=432&classId=…` | wyszukiwanie; `modLoaderType` musi iść w parze z `gameVersion`; `modLoaderTypes` (lista) nadpisuje `modLoaderType` |
| `GET /v1/mods/{modId}` | dane moda (w tym `allowModDistribution`, `latestFilesIndexes[]`) |
| `GET /v1/mods/{modId}/files?gameVersion=&modLoaderType=&index=&pageSize=` | lista plików |
| `GET /v1/mods/{modId}/files/{fileId}` | plik: `fileName`, `downloadUrl` (może być `null`), `hashes[]` (`{value, algo}`), `fileLength`, `dependencies[]` (`{modId, relationType}`), `fileFingerprint`, `isServerPack` |
| `POST /v1/mods/files` | batch: body `{fileIds: [...]}` |
| `GET /v1/mods/{modId}/files/{fileId}/download-url` | URL pobierania |
| `POST /v1/fingerprints` / `POST /v1/fingerprints/{gameId}` | identyfikacja plików: body `{fingerprints: [...]}` |

Fingerprint = MurmurHash2 (32-bit) z zawartości pliku **po usunięciu bajtów białych znaków** 9, 10, 13, 32 (tak liczy
Prism, `HashUtils.cpp`; dokumentacja CF algorytmu nie opisuje).

### Ograniczenie dystrybucji
Gdy autor wyłączy dystrybucję przez API (`allowModDistribution=false`), `downloadUrl` jest `null`
⚠️ do weryfikacji (dokumentacja pokazuje pole `allowModDistribution` i `downloadUrl`, ale nie opisuje tej zależności
wprost; zachowanie znane z Prism i innych launcherów).
Opcje: (1) link dla gracza do ręcznego pobrania + wykrycie pliku w folderze Pobrane (tak robi Prism),
(2) hosting pliku na VPS — **tylko jeśli licencja moda na to pozwala**, (3) zamiennik z Modrinth.

### Warunki API (3rd Party API Terms and Conditions, aktualizacja 2024-08-14)
- Klucz jest **nieprzenoszalny i nie może być udostępniany ani ujawniany** osobom trzecim → wbudowanie w launcher
  rozdawany znajomym byłoby naruszeniem.
- Zakaz „save or cache any data obtained through the API” — ⚠️ niejasne, czy obejmuje zapisanie rozwiązanych
  `downloadUrl`/hashy w naszym manifeście (do decyzji/konsultacji, zob. pytania).
- Zakaz budowania produktu konkurującego z CF (launcher dla znajomych raczej nie, ale warto mieć na uwadze).

### Klucz dla pobrań z CDN (blog CurseForge, 2026-06-10)
- Pobrania z `https://edge.forgecdn.net/files/{id}/{subId}/{filename}` mają wymagać klucza (`x-api-key` lub
  `?api-key=`) **od 16 lipca** (rok w poście nie podany; z kontekstu 2026); bez klucza `401 Unauthorized`.
  CF chce, by „każda integracja uwierzytelniała się własnym kluczem”.
- Test 2026-12-14 (bez klucza): ten sam istniejący plik — `mediafilez.forgecdn.net` → `206` (działa),
  `edge.forgecdn.net` → `404`. Post nie wspomina `mediafilez`; nie wiadomo, czy to trwałe ⚠️ do weryfikacji.

### Klucz API w kliencie
Wbudowanie klucza w launcher ujawnia go użytkownikom — **niedozwolone** przez warunki API (zakaz udostępniania klucza).
Wzorzec: VPS (`blopctl pack`) rozwiązuje `downloadUrl` i hashe w czasie budowania manifestu → launcher pobiera
bezpośrednio z CDN CurseForge bez klucza. Po wprowadzeniu klucza dla CDN ten wzorzec działa tylko przez
`mediafilez.forgecdn.net` (jeśli zostanie otwarty) albo przez pośrednika na VPS — zob. pytania.

## Wpływ na launcher

- W launcherze brak klucza CF; wszystkie dane CF przychodzą w manifeście.
- Stan kodu (2026-12-14): `blopctl pack` odrzuca źródło `curseforge`/`cf:` („wymagają klucza API”); w kontrakcie
  (`packs/types.rs`, `blopctl` `lock.rs`) wariant `Curseforge` istnieje, ale nie jest używany w praktyce.
- Przed włączeniem CF trzeba rozstrzygnąć kwestię klucza dla CDN i zakazu cache'owania (poniżej).
- Obsługa wpisów „manual download required” w UI synchronizacji.
- Weryfikacja `sha1` z manifestu.

## Otwarte pytania

- [x] Klucz CurseForge → **właściciel założy; klucz tylko w pack-builderze na VPS** (2026-12-11).
- [x] Mody bez dystrybucji → **zamienniki z Modrinth albo pominięcie**; bez hostowania na VPS (2026-12-11). Pack-builder ostrzega przy takich modach.
- [ ] Klucz dla CDN (`edge.forgecdn.net`, od 16.07): launcher pobiera przez `mediafilez.forgecdn.net` (dziś działa bez
  klucza, niepewne), przez proxy w blop-hub (klucz na VPS; ruch przez łącze domowe), czy rezygnujemy z CF całkowicie
  (tylko Modrinth)?
- [ ] Czy zapis rozwiązanych `downloadUrl`/hashy CF w manifeście jest zgodny z zakazem „save or cache any data”
  z 3rd Party API Terms? (ew. pytanie do supportu CF przy wnioskowaniu o klucz).

## Powiązane

- [Loadery](mod-loaders.md) — `modLoaderType`.
- [Modrinth API](modrinth-api.md) — preferowana alternatywa.
- [Formaty paczek](modpack-formats.md) — format `manifest.json` CurseForge.
- [Manifest paczki](modpack-manifest.md) — źródło `curseforge` w naszym formacie.
- [Serwer VPS](../08-architecture/vps-server.md) — gdzie żyje klucz API.
