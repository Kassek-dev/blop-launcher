---
id: mc-game-files
title: Pliki gry — biblioteki, assety, natives
category: minecraft
status: verified
updated: 2026-12-14
depends_on: [mc-version-manifest]
related: [mc-launch-process, mod-sync]
sources: [https://minecraft.wiki/w/Client.json, https://minecraft.wiki/w/.minecraft, https://piston-meta.mojang.com/mc/game/version_manifest_v2.json, https://piston-meta.mojang.com/v1/packages/7e90925bc346071a7506530c0e742b3ffb18f876/22w17a.json, https://piston-meta.mojang.com/v1/packages/b86d6384f3e09c0bc686a257046944fe643e202a/1.19-pre1.json, https://piston-meta.mojang.com/v1/packages/3a6156214e8e872d28b5b9e8a0ec6d668db7508c/26.4.json]
---

# Pliki gry — biblioteki, assety, natives

> **TL;DR:** Na podstawie version JSON launcher pobiera jar klienta, biblioteki (Maven), assety (adresowane
> hashem) i natives. Od 1.19-pre1 natives to zwykłe biblioteki `…:natives-<os>` na classpath; wcześniej jary
> z `classifiers` do rozpakowania. Większość plików można współdzielić między instancjami.

## Kontekst

To największa część ruchu sieciowego przy pierwszej instalacji. Dobra organizacja katalogów pozwala nie
pobierać tych samych plików dla każdej paczki.

## Szczegóły

### Źródła
| Co | Skąd |
|----|------|
| Jar klienta | `downloads.client.url` z version JSON (`piston-data.mojang.com/v1/objects/<sha1>/client.jar`) |
| Biblioteki | `libraries[].downloads.artifact.url` (`https://libraries.minecraft.net/...`); loadery: własne Maveny |
| Asset index | `assetIndex.url` → JSON `objects: { "<ścieżka>": { hash, size } }` |
| Obiekty assetów | `https://resources.download.minecraft.net/<hash[0:2]>/<hash>` |
| Log config | `logging.client.file.url` |

### Biblioteki
- `name` w formacie Maven `group:artifact:version[:classifier][@ext]` → ścieżka
  `group/z/kropkami/na/slashe/artifact/version/artifact-version[-classifier].jar`.
- Gdy brak `downloads` (częste w JSON-ach loaderów) — URL = `url` repozytorium + ścieżka Maven.
- Jedna lista może zawierać ten sam artefakt w dwóch wersjach z różnymi `rules` (np. 1.16.5/1.18.2: LWJGL 3.2.1
  tylko dla `osx`, 3.2.2 dla reszty) — reguły wybierają właściwy.

### Natives — dwa formaty (sprawdzone na version JSON-ach Mojanga)
- **Stary (do 22w17a włącznie, m.in. 1.18.2)**: biblioteka ma `natives: {os → klasyfikator}` (np.
  `natives-${arch}` w bardzo starych), `downloads.classifiers.<klasyfikator>` (jar) i `extract.exclude`
  (`META-INF/`). Launcher rozpakowuje jar do katalogu natives i podaje `-Djava.library.path`.
- **Nowy**: biblioteki `group:artifact:version:natives-<platforma>` (`natives-linux`, `natives-windows`,
  `natives-windows-arm64`, `natives-macos-arm64`…) z `downloads.artifact` i `rules` po `os`. Forma pojawiła się w
  22w18a (tylko Windows ARM), a od **1.19-pre1** dotyczy wszystkich platform; `natives` i `classifiers` zniknęły
  (minecraft.wiki Client.json; potwierdzone: 22w17a — 8 bibliotek ze starym `natives`, 1.19-pre1 — 0, 42 wpisy `:natives-`).
  Jary idą na classpath, LWJGL sam wypakowuje bibliotekę do `-Dorg.lwjgl.system.SharedLibraryExtractPath`.
- **26.2+**: argumenty JVM kierują różne natives do podkatalogów `${natives_directory}/java|jna|lwjgl|netty` — gra sama
  je tworzy; launcher podaje tylko `natives_directory` (zob. [mc-launch-process](mc-launch-process.md)).

### Assety
- Indeksy dla nowoczesnych wersji: `objects/<hh>/<hash>`. Bardzo stare indeksy (`legacy`, `pre-1.6`) mają
  `virtual: true` lub `map_to_resources: true` i wymagają kopiowania plików pod nazwami — `blop-core` je odrzuca
  („legacy asset layout is not supported”). ⚠️ do weryfikacji: dokładny zakres wersji z tymi flagami (z pamięci: < 1.7.3).
- `assetIndex.id` od 1.21.x to liczba (`29` w 1.21.11, `36` w 26.4).

### Układ katalogów (zatwierdzony 2026-12-11, wzorowany na Modrinth App; zaimplementowany w `blop-core::paths`)
```
<data>/
  shared/
    libraries/            # wspólne biblioteki (Maven layout)
    assets/indexes/       # <id>.json
    assets/objects/       # <hh>/<hash>
    assets/log_configs/   # konfiguracje log4j (logging.client.file.id)
    versions/<id>/        # <id>.json, <id>.jar; versions/version_manifest_v2.json (cache)
  runtimes/<component>/   # Java — zob. mc-java-runtime (ADR-0008)
  logs/                   # logi launchera (rotacja)
  settings.json           # ustawienia launchera (schemas/launcher-settings.schema.json)
  instances/<pack-id>/
    .minecraft/           # gameDir: mods/, config/, saves/, resourcepacks/, options.txt
    natives/              # rozpakowane natives (stary format) / natives_directory dla nowych wersji
    instance.json         # stan instancji — zob. mod-sync
```

### Zgodność z kodem (`blop-core`, stan 2026-12-14)
- `install::game_downloads` pobiera jar klienta, `Library::file` (classpath) **i** `Library::native` (stary format),
  oraz log config; `launch::extract_natives` rozpakowuje stare natives do `instances/<id>/natives/` przed każdym
  startem (z pominięciem `extract.exclude`, ochrona przed `..`). Stary format jest więc obsługiwany (wcześniejsza
  notatka „nieobsługiwane w MVP” jest nieaktualna).
- `${arch}` w klasyfikatorze zamieniany na `32`/`64`.
- Biblioteka z pustym `url` (jar z instalatora Forge) → błąd przy pobieraniu, jeśli nie ma go lokalnie.

## Wpływ na launcher

- Pobieranie równoległe (limit np. 8–16 połączeń), retry, weryfikacja `sha1` i `size`.
- Pliki zapisywane atomowo (tmp → rename), żeby przerwanie nie zostawiało uszkodzonych jarów.
- Wspólny `shared/` między instancjami (oszczędność GB).
- Funkcja „Napraw instancję” = ponowna weryfikacja hashy.
- Obsługa obu formatów natives jest konieczna, jeśli paczki będą na Forge 1.12.2–1.18.2 (wymóg „Forge od 1.12.2”).

## Otwarte pytania

- [x] Lokalizacja `<data>` → Windows `%APPDATA%\blop-launcher`, Linux `$XDG_DATA_HOME/blop-launcher` (2026-12-11, [ADR-0008](../01-project/decisions/ADR-0008.md)).
- [x] Czy pozwalamy graczowi zmienić folder danych? → **nie** (stała lokalizacja per system), 2026-12-11.
- [x] Linux: `~/.local/share` (XDG) zamiast widocznego `~/blop-launcher` → **XDG**; podfolder paczek nazywa się **`instances`** jak w Modrinth/CurseForge/Prism (potwierdzone przez właściciela po teście M1, 2026-12-11). Łatwy dostęp: F-29 „Otwórz folder paczki”.
- [x] Gdzie instaluje się sam program? → osobno od danych: Windows NSIS `%LOCALAPPDATA%\Programs\Blop Launcher`, Linux AppImage dowolnie (skrypt: `~/.local/opt/blop-launcher/`) / .deb `/usr/bin` — aktualizacja ani odinstalowanie nie ruszają światów.
- [x] Od której wersji nowy format natives → **1.19-pre1** (22w18a tylko Windows ARM), 2026-12-14.
- [ ] Czy `natives/` dla nowych wersji (26.2+: podkatalogi `java/jna/lwjgl/netty`) czyścić przy starcie jak w starym formacie, czy zostawić grze?

## Powiązane

- [Manifest wersji](mc-version-manifest.md) — źródło listy plików.
- [Proces uruchamiania](mc-launch-process.md) — classpath i natives w komendzie.
- [Synchronizacja modów](../04-launcher/mod-sync.md) — analogiczny mechanizm dla modów i configów.
