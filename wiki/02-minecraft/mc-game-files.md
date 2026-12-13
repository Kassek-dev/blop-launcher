---
id: mc-game-files
title: Pliki gry — biblioteki, assety, natives
category: minecraft
status: draft
updated: 2026-12-13
depends_on: [mc-version-manifest]
related: [mc-launch-process, mod-sync]
sources: [https://minecraft.wiki/w/Client.json, https://minecraft.wiki/w/.minecraft]
---

# Pliki gry — biblioteki, assety, natives

> **TL;DR:** Na podstawie version JSON launcher pobiera jar klienta, biblioteki (Maven), assety (adresowane
> hashem) i natives. Większość tych plików można współdzielić między instancjami.

## Kontekst

To największa część ruchu sieciowego przy pierwszej instalacji. Dobra organizacja katalogów pozwala nie
pobierać tych samych plików dla każdej paczki.

## Szczegóły

### Źródła
| Co | Skąd |
|----|------|
| Jar klienta | `downloads.client.url` z version JSON |
| Biblioteki | `libraries[].downloads.artifact.url` (zwykle `https://libraries.minecraft.net/...`); loadery: własne Mavény |
| Asset index | `assetIndex.url` → JSON `objects: { "<ścieżka>": { hash, size } }` |
| Obiekty assetów | `https://resources.download.minecraft.net/<hash[0:2]>/<hash>` |
| Log config | `logging.client.file.url` |

### Biblioteki
- `name` w formacie Maven `group:artifact:version[:classifier]` → ścieżka `group/z/kropkami/na/slashe/artifact/version/artifact-version[-classifier].jar`.
- Gdy brak `downloads` (częste w JSON-ach loaderów) — URL = `url` repozytorium + ścieżka Maven.
- **Natives**: starsze wersje — `natives` + `downloads.classifiers` (jar do rozpakowania z `extract.exclude`);
  nowsze (1.19+) — osobne wpisy bibliotek z klasyfikatorem `natives-<os>` i `rules`, LWJGL sam rozpakowuje.
  ⚠️ do weryfikacji, od której wersji dokładnie.

### Układ katalogów (zatwierdzony 2026-12-11, wzorowany na Modrinth App; zaimplementowany w `blop-core::paths`)
```
<data>/
  shared/
    libraries/            # wspólne biblioteki (Maven layout)
    assets/indexes/       # <id>.json
    assets/objects/       # <hh>/<hash>
    versions/<id>/        # <id>.json, <id>.jar
  runtimes/<component>/   # Java — zob. mc-java-runtime (ADR-0008)
  logs/                   # logi launchera (rotacja)
  settings.json           # ustawienia launchera (schemas/launcher-settings.schema.json)
  instances/<pack-id>/
    .minecraft/           # gameDir: mods/, config/, saves/, resourcepacks/, options.txt
    natives/              # rozpakowane natives (starsze wersje)
    instance.json         # stan instancji — zob. mod-sync
```

## Wpływ na launcher

- Pobieranie równoległe (limit np. 8–16 połączeń), retry, weryfikacja `sha1` i `size`.
- Pliki zapisywane atomowo (tmp → rename), żeby przerwanie nie zostawiało uszkodzonych jarów.
- Wspólny `shared/` między instancjami (oszczędność GB).
- Funkcja „Napraw instancję” = ponowna weryfikacja hashy.

## Otwarte pytania

- [x] Lokalizacja `<data>` → Windows `%APPDATA%\blop-launcher`, Linux `$XDG_DATA_HOME/blop-launcher` (2026-12-11, [ADR-0008](../01-project/decisions/ADR-0008.md)).
- [x] Czy pozwalamy graczowi zmienić folder danych? → **nie** (stała lokalizacja per system), 2026-12-11.
- [x] Linux: `~/.local/share` (XDG) zamiast widocznego `~/blop-launcher` → **XDG**; podfolder paczek nazywa się **`instances`** jak w Modrinth/CurseForge/Prism (potwierdzone przez właściciela po teście M1, 2026-12-11). Łatwy dostęp: F-29 „Otwórz folder paczki”.
- [x] Gdzie instaluje się sam program? → osobno od danych: Windows NSIS `%LOCALAPPDATA%\Programs\Blop Launcher`, Linux AppImage dowolnie (skrypt: `~/.local/opt/blop-launcher/`) / .deb `/usr/bin` — aktualizacja ani odinstalowanie nie ruszają światów.

## Powiązane

- [Manifest wersji](mc-version-manifest.md) — źródło listy plików.
- [Proces uruchamiania](mc-launch-process.md) — classpath i natives w komendzie.
- [Synchronizacja modów](../04-launcher/mod-sync.md) — analogiczny mechanizm dla modów i configów.
