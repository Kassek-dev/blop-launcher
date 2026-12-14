---
id: mod-loaders
title: Loadery modów (Fabric, Quilt, Forge, NeoForge)
category: modding
status: verified
updated: 2026-12-14
depends_on: [mc-version-manifest]
related: [mc-launch-process, modpack-manifest, modrinth-api]
sources: [https://meta.fabricmc.net/, https://meta.fabricmc.net/v2/versions/loader/1.21.1, https://meta.quiltmc.org/, https://meta.quiltmc.org/v3/versions/loader/1.21.1/0.27.1/profile/json, https://maven.neoforged.net/api/maven/versions/releases/net/neoforged/neoforge, https://maven.neoforged.net/api/maven/versions/releases/net/neoforged/forge, https://neoforged.net/news/26.1release/, https://maven.neoforged.net/, https://files.minecraftforge.net/, https://files.minecraftforge.net/net/minecraftforge/forge/promotions_slim.json, https://maven.minecraftforge.net/net/minecraftforge/forge/]
---

# Loadery modów (Fabric, Quilt, Forge, NeoForge)

> **TL;DR:** Fabric i Quilt instaluje się prosto (gotowy version JSON z API meta). Forge i NeoForge (1.13+)
> wymagają uruchomienia instalatora z „processorami”, co jest najtrudniejszą częścią obsługi loaderów.

## Kontekst

Każda paczka używa dokładnie jednego loadera w konkretnej wersji. Launcher musi go zainstalować automatycznie
na podstawie [manifestu paczki](modpack-manifest.md).

## Szczegóły

### Fabric
- Lista wersji loadera: `GET https://meta.fabricmc.net/v2/versions/loader/<mc_version>`
- Gotowy profil: `GET https://meta.fabricmc.net/v2/versions/loader/<mc_version>/<loader_version>/profile/json`
  → version JSON z `inheritsFrom: <mc_version>`, `mainClass`, `libraries` (z `url` repozytorium Maven).
- Instalacja = zapisz JSON + pobierz biblioteki. Brak processorów.
- Sprawdzone w M3 (2026-12-11, `blop-core::loaders::fabric`, loader 0.20.1 + MC 1.21.4): profil ma 8 bibliotek z `sha1`/`size`,
  **poza samym `net.fabricmc:fabric-loader`** (tylko `name` + `url`) — sha1 bierzemy z Mavena (`<plik>.jar.sha1`).
  Profil scalony z vanilla musi pamiętać jar klienta wanilii (pole `jar`), bo `id` profilu to `fabric-loader-<ver>-<mc>`.

### Quilt
- Analogicznie do Fabric, ale **API v3**: `GET https://meta.quiltmc.org/v3/versions/loader/<mc>` (lista; wpisy mają
  też `file_size` i `hashes`) i `GET https://meta.quiltmc.org/v3/versions/loader/<mc>/<loader>/profile/json` →
  version JSON (`id` `quilt-loader-<loader>-<mc>`, `inheritsFrom`, `mainClass`
  `org.quiltmc.loader.impl.launch.knot.KnotClient`, `libraries`). Sprawdzone na żywo 2026-12-14 (MC 1.21.1, loader 0.27.1).
- Zgodny z większością modów Fabric ⚠️ do weryfikacji (deklaracja projektu Quilt; nie testowaliśmy). Poza zakresem (R-12).

### NeoForge (1.20.1+, następca Forge dla nowych wersji)
- Dla **1.20.1** NeoForge publikował artefakt pod starą nazwą: `net.neoforged:forge` (`1.20.1-47.1.x`,
  `https://maven.neoforged.net/releases/net/neoforged/forge/…`); od 1.20.2 — `net.neoforged:neoforge`. Launcher dla
  1.20.1 używa Forge (`maven.minecraftforge.net`), więc „NeoForge 1.20.1” nie jest obsługiwany — decyzja właściciela
  (2026-12-14): ukryć. Reguła `loaders::versions::neoforge_supported` (NeoForge od MC 1.20.2): kreator paczki od zera
  bierze wersje z `net/neoforged/neoforge` (od 1.20.2), lista wersji modpacka z Modrinth pomija wersje tylko na
  NeoForge 1.20.1, plik `.mrpack` z `neoforge` + 1.20.1 → błąd `local.neoforgeOld`, `blopctl` (nowa paczka, import
  modpacka) podpowiada `--loader forge`.
- **Wersjonowanie:** do 1.21.x `<minor>.<patch>.<build>` (MC `1.21.1` → `21.1.x`). Od **MC 26.1** (nowy schemat Mojanga
  rok.drop.hotfix) NeoForge ma **4 składniki**: `26.1.0.10-beta` = MC `26.1.0` (26.1, hotfix 0) + wydanie NeoForge `10`;
  `-beta` = dozwolone zmiany łamiące. MC 26.1 wymaga **Javy 25**; Mojang usunął obfuskację (NeoForm:
  `<mc>-<build>`, np. `26.1-1`). `loaders::versions` obsługuje już oba schematy (test `neoforge`).
- Instalator: `https://maven.neoforged.net/releases/net/neoforged/neoforge/<ver>/neoforge-<ver>-installer.jar`
- Instalator zawiera `install_profile.json` (biblioteki + `processors` — kroki uruchamiane Javą, np. patchowanie
  jara klienta) i `version.json`.
- Opcje: (a) uruchomić instalator headless, (b) wykonać processory samodzielnie (tak robią Prism/Modrinth App).
  **Wybrane (b)** — zgodnie z app-structure; kontrola nad pobieraniem, hashami i postępem.
- Sprawdzone w M4 (2026-12-11, `blop-core::loaders::neoforge`, od 0.5.0 `loaders::forge` z `Flavor::NeoForge`, NeoForge 21.1.268 + MC 1.21.1, spike S-6):
  - wersje: `GET https://maven.neoforged.net/api/maven/versions/releases/net/neoforged/neoforge` → `{isSnapshot, versions: [...]}`
    (sprawdzone 2026-12-14: 1914 wersji, rosnąco, ostatnie `26.4.0.x-beta`); kod launchera czyta też
    `maven-metadata.xml` z tego samego repo; prefiks z wersji MC (`1.21.1` → `21.1.`, `26.1.2` → `26.1.2.`), bety mają `-beta`;
  - instalator (7 MB) to kontener: `install_profile.json` (spec 1: `data`, `processors`, 70 bibliotek) + `version.json`
    (47 bibliotek, `mainClass` `cpw.mods.bootstraplauncher.BootstrapLauncher`, `inheritsFrom` 1.21.1, `-p …` moduły JVM);
  - `data[KEY].client`: `[maven@ext]` → ścieżka w `libraries/`, `'literał'`, `/data/client.lzma` → plik z instalatora;
    wbudowane: `SIDE`, `MINECRAFT_JAR`, `MINECRAFT_VERSION`, `ROOT`, `INSTALLER`, `LIBRARY_DIR`;
  - processory klienta (6 z 10; `sides` brak lub `client`): `MCP_DATA`, `DOWNLOAD_MOJMAPS` (sam pobiera z Mojanga), `MERGE_MAPPING`,
    `jarsplitter`, `AutoRenamingTool`, `binarypatcher` → `libraries/net/neoforged/neoforge/<v>/neoforge-<v>-client.jar`;
    uruchamiane `java -cp <jar;classpath> <Main-Class z MANIFEST.MF> <args>`; `outputs` w 21.1 puste (brak hashy do sprawdzenia);
  - czas: ok. 60 s przy pierwszej instalacji (z pobraniem MC), potem ok. 2 s (znacznik `.blop-processed` = sha1 profilu);
  - ⚠️ `-DignoreList=client-extra,${version_name}.jar`: jar klienta na classpath musi nazywać się jak profil
    (`versions/neoforge-<v>/neoforge-<v>.jar`) — robimy hardlink (fallback kopia) do jara wanilii, inaczej konflikt modułów;
  - gra startuje do menu z Sodium i FerriteCore (Sodium dociąga własne moduły zgodności Fabric API).

### Forge (od 1.12.2)
- Maven: `https://maven.minecraftforge.net/net/minecraftforge/forge/<mc>-<ver>/forge-<mc>-<ver>-installer.jar` (+ `.sha1`).
- Wersje: `promotions_slim.json` → `{promos: {"<mc>-recommended": "47.4.28", "<mc>-latest": "47.4.29", …}}`; nie każda
  wersja MC ma `recommended`. Wersja Forge jest per MC (`47.3.0`), artefakt Maven to `<mc>-<forge>`; profil
  w `versions/` nazywa się `<mc>-forge-<forge>`.
- Sprawdzone w 0.5.0 (2026-12-13, `blop-core::loaders::forge`, wspólny kod z NeoForge; instalacja + start do menu
  głównego na Linuksie): **1.12.2-14.23.5.2860**, **1.16.5-36.2.39**, **1.20.1-47.3.0**. Wnioski z inspekcji instalatorów:
  - wszystkie trzy mają ten sam „nowy” format: `install_profile.json` (`spec` 0 lub 1) + `version.json` w korzeniu
    + `maven/` z bibliotekami w środku (sam jar Forge ma w `version.json` pusty `url` — kopiujemy go z `maven/`
    do `libraries/` i zostawiamy na classpath);
  - **1.12.2** (`spec` 0): zero processorów i pusty `data`; `version.json` z `minecraftArguments`
    (`--tweakClass net.minecraftforge.fml.common.launcher.FMLTweaker`), `mainClass` `net.minecraft.launchwrapper.Launch`,
    Java 8 (jre-legacy z wanilii). Stare buildy 1.12.2 / starsze MC mają `versionInfo` wewnątrz `install_profile.json`
    — nieobsługiwane (czytelny błąd „wybierz nowszy build”);
  - **1.16.5** (`spec` 0): 4 processory (MCP_DATA, jarsplitter, SpecialSource, binarypatcher) bez `sides`,
    `BINPATCH` = `/data/client.lzma`; `mainClass` `cpw.mods.modlauncher.Launcher`, `--launchTarget fmlclient`; Java 8;
  - **1.20.1** (`spec` 1): jak NeoForge — `DOWNLOAD_MOJMAPS`, `MERGE_MAPPING`, jarsplitter, ForgeAutoRenamingTool,
    binarypatcher; processory `server` pomijamy; `BootstrapLauncher` + `-p …`; Java 17;
  - ⚠️ `outputs` mają sha1 (`MC_SLIM_SHA` itd.), ale **na systemach z `zlib-ng` (Arch/CachyOS: `zlib-ng-compat`)**
    Java runtime Mojanga linkuje systemowe `libz.so.1` i jarsplitter zapisuje te same pliki inaczej skompresowane →
    inny sha1 (niezależnie od strefy czasowej, sprawdzone). Oficjalny instalator by się tu wywrócił; my tylko
    logujemy ostrzeżenie (`!!` w `install.log`), bo wejścia są weryfikowane wcześniej;
  - starsze wersje MC (< 1.19) mają natywne biblioteki LWJGL jako `classifiers` + `natives` — launcher pobiera je
    i rozpakowuje (bez `extract.exclude`, np. `META-INF/`) do `instances/<id>/natives` przed każdym startem;
  - przy scalaniu profilu z wanilią duplikaty usuwamy tylko „loader nad rodzicem”: 1.16.5 ma `lwjgl-glfw` 3.2.1
    (macOS) i 3.2.2 (reszta) — wcześniejsza deduplikacja w obrębie jednej listy gubiła wariant dla Linuksa/Windows.
- Serwer gry: itzg `TYPE=FORGE`, `FORGE_VERSION=<forge>` (krótka wersja), obraz `-java8` dla 1.12.2/1.16.5 (wg
  `javaVersion` z manifestu Mojanga). `blopctl pack`: `--loader forge`, `latest` = recommended → latest, pełna wersja
  skracana do krótkiej, Forge < 1.12.2 odrzucany.

### Dane pomocnicze
- **Prism Launcher meta** (`https://meta.prismlauncher.org/`) — znormalizowane metadane wielu loaderów, przydatne jako referencja formatu ⚠️ do weryfikacji licencji/zgody na użycie (nie używamy).
- Endpointy używane w kodzie (`loaders/fabric.rs`, `loaders/forge.rs`, `loaders/versions.rs`), wszystkie odpowiadają
  na żywo (2026-12-14): `meta.fabricmc.net/v2/versions/game`, `…/v2/versions/loader[/<mc>/<loader>/profile/json]`,
  `maven.neoforged.net/releases/net/neoforged/neoforge/maven-metadata.xml` + instalatory,
  `files.minecraftforge.net/…/promotions_slim.json`, `maven.minecraftforge.net/…/forge-<mc>-<ver>-installer.jar(.sha1)`.

## Wpływ na launcher

- Abstrakcja `LoaderInstaller` z implementacjami per loader; wynik: scalony version JSON.
- Wymagane: **Fabric + Forge + NeoForge** ([R-12](../01-project/requirements.md)). Forge i NeoForge mają wspólny mechanizm processorów → jedna implementacja dla obu (`loaders::forge`, `Flavor`). Fabric + NeoForge w MVP, Forge w 0.5.0.
- Instalacja Forge/NeoForge wymaga działającej Javy już przed instalacją (processory).
- MC 26.x: Java 25 (runtime z manifestu Mojanga) i NeoForge z 4-składnikową wersją — parser wersji już to obsługuje;
  instalatora NeoForge dla 26.x nie testowaliśmy (brak obfuskacji może zmienić zestaw processorów).

## Otwarte pytania

- [x] Jakich loaderów używają planowane paczki właściciela? → **Fabric, Forge, NeoForge** (2026-12-11; [R-12](../01-project/requirements.md)). Quilt poza zakresem.
- [x] Które wersje Forge? → **od 1.12.2 wzwyż** (2026-12-11). Zweryfikowane 2026-12-13: aktualne buildy 1.12.2 mają ten sam format instalatora co 1.13+ (bez processorów), więc wystarcza jedna ścieżka; launchwrapper + `minecraftArguments` obsługiwał już launcher.
- [ ] Czy sprawdzić instalację NeoForge dla MC 26.x (zestaw processorów po usunięciu obfuskacji, Java 25) spike'iem jak S-6?
- [x] NeoForge dla 1.20.1 (`net.neoforged:forge`) — obsługiwać, czy wystarcza Forge 1.20.1? → nie obsługiwać, ukryć; 1.20.1 = Forge (właściciel, 2026-12-14).
- [x] Forge na Windows → instalacja 1.12.2 / 1.16.5 / 1.20.1 przechodzi na runnerze Windows (`spike-install.yml`, 2026-12-13); start gry sprawdzony tylko na Linuksie.

## Powiązane

- [Manifest wersji](../02-minecraft/mc-version-manifest.md) — dziedziczenie `inheritsFrom`.
- [Proces uruchamiania](../02-minecraft/mc-launch-process.md) — mainClass i argumenty loadera.
- [Manifest paczki](modpack-manifest.md) — gdzie deklarujemy loader.
- [Modrinth API](modrinth-api.md) — filtrowanie wersji modów po loaderze.
