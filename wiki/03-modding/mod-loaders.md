---
id: mod-loaders
title: Loadery modów (Fabric, Quilt, Forge, NeoForge)
category: modding
status: draft
updated: 2026-12-11
depends_on: [mc-version-manifest]
related: [mc-launch-process, modpack-manifest, modrinth-api]
sources: [https://meta.fabricmc.net/, https://meta.quiltmc.org/, https://maven.neoforged.net/, https://files.minecraftforge.net/]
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
- Analogicznie: `https://meta.quiltmc.org/v3/versions/loader/<mc>/<loader>/profile/json` ⚠️ do weryfikacji.
- Zgodny z większością modów Fabric.

### NeoForge (1.20.1+, następca Forge dla nowych wersji)
- Instalator: `https://maven.neoforged.net/releases/net/neoforged/neoforge/<ver>/neoforge-<ver>-installer.jar`
- Instalator zawiera `install_profile.json` (biblioteki + `processors` — kroki uruchamiane Javą, np. patchowanie
  jara klienta) i `version.json`.
- Opcje: (a) uruchomić instalator headless (⚠️ do weryfikacji flaga `--install-client` / `--installClient`),
  (b) zaimplementować wykonywanie processorów samodzielnie (tak robią Prism/Modrinth App).

### Forge (legacy i aktualny)
- Maven: `https://maven.minecraftforge.net/net/minecraftforge/forge/<mc>-<ver>/forge-<mc>-<ver>-installer.jar`
- 1.13+ — jak NeoForge (processory). ≤1.12.2 — prostszy format (universal jar).

### Dane pomocnicze
- **Prism Launcher meta** (`https://meta.prismlauncher.org/`) — znormalizowane metadane wielu loaderów, przydatne jako referencja formatu ⚠️ do weryfikacji licencji/zgody na użycie.

## Wpływ na launcher

- Abstrakcja `LoaderInstaller` z implementacjami per loader; wynik: scalony version JSON.
- Wymagane: **Fabric + Forge + NeoForge** ([R-12](../01-project/requirements.md)). Forge i NeoForge mają wspólny mechanizm processorów → jedna implementacja dla obu. Kolejność w MVP — decyzja w etapie 6.
- Instalacja Forge/NeoForge wymaga działającej Javy już przed instalacją (processory).

## Otwarte pytania

- [x] Jakich loaderów używają planowane paczki właściciela? → **Fabric, Forge, NeoForge** (2026-12-11; [R-12](../01-project/requirements.md)). Quilt poza zakresem.
- [x] Które wersje Forge? → **od 1.12.2 wzwyż** (2026-12-11). Potrzebne dwie ścieżki instalacji: legacy (1.12.2 — universal jar, bez processorów, Java 8) i modern (1.13+ — processory). ⚠️ zweryfikować szczegóły formatu 1.12.2 (np. `launchwrapper`, `minecraftArguments`).

## Powiązane

- [Manifest wersji](../02-minecraft/mc-version-manifest.md) — dziedziczenie `inheritsFrom`.
- [Proces uruchamiania](../02-minecraft/mc-launch-process.md) — mainClass i argumenty loadera.
- [Manifest paczki](modpack-manifest.md) — gdzie deklarujemy loader.
- [Modrinth API](modrinth-api.md) — filtrowanie wersji modów po loaderze.
