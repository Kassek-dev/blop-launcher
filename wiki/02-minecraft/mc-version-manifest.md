---
id: mc-version-manifest
title: Manifest wersji i version JSON
category: minecraft
status: draft
updated: 2026-12-11
depends_on: []
related: [mc-game-files, mc-launch-process, mod-loaders]
sources: [https://piston-meta.mojang.com/mc/game/version_manifest_v2.json, https://minecraft.wiki/w/Version_manifest.json, https://minecraft.wiki/w/Client.json]
---

# Manifest wersji i version JSON

> **TL;DR:** Mojang publikuje listę wszystkich wersji (`version_manifest_v2.json`), a każda wersja ma własny
> „version JSON” opisujący biblioteki, assety, argumenty i wymaganą Javę. To fundament instalacji i uruchamiania gry.

## Kontekst

Launcher nie „zna” wersji gry na sztywno — pobiera je z metadanych Mojang. Loadery modów
([mod-loaders](../03-modding/mod-loaders.md)) dostarczają własne version JSON-y, które **dziedziczą** z vanilla.

## Szczegóły

### Manifest wersji
- URL: `https://piston-meta.mojang.com/mc/game/version_manifest_v2.json`
- `latest.release`, `latest.snapshot`
- `versions[]`: `id`, `type` (`release` | `snapshot` | `old_beta` | `old_alpha`), `url` (version JSON),
  `time`, `releaseTime`, `sha1` (hash version JSON — tylko w v2), `complianceLevel`.

### Version JSON (najważniejsze pola)
| Pole | Opis |
|------|------|
| `id`, `type`, `mainClass` | identyfikator, typ, klasa startowa (`net.minecraft.client.main.Main`) |
| `inheritsFrom` | (w JSON-ach loaderów) wersja bazowa, z którą trzeba scalić dane |
| `arguments.game` / `arguments.jvm` | argumenty (1.13+) — stringi lub obiekty z `rules` |
| `minecraftArguments` | argumenty gry w starszych wersjach (<1.13), jeden string |
| `assetIndex` | `id`, `url`, `sha1`, `size`, `totalSize` |
| `downloads.client` | jar klienta (`url`, `sha1`, `size`); też `server`, `client_mappings` |
| `libraries[]` | `name` (Maven coords), `downloads.artifact`, `downloads.classifiers` (stare natives), `rules`, `natives` |
| `javaVersion` | `component` (np. `java-runtime-delta`) i `majorVersion` — zob. [mc-java-runtime](mc-java-runtime.md) |
| `logging.client` | konfiguracja log4j (plik XML + argument `-Dlog4j.configurationFile=${path}`) |

### Reguły (`rules`)
Lista `{action: allow|disallow, os: {name, arch, version}, features: {...}}`. Element jest użyty, jeśli
ostatnia pasująca reguła ma `allow`. `os.name`: `windows` | `osx` | `linux`.

### Numeracja wersji ⚠️ do weryfikacji
Od 2026 Mojang przeszedł na numerację rok.wydanie (np. `26.1`) zamiast `1.21.x`. Launcher nie powinien
parsować numerów semantycznie — porównuje po `releaseTime` z manifestu.

## Wpływ na launcher

- Cache manifestu z TTL; tryb offline korzysta z ostatniej kopii.
- Weryfikacja `sha1` version JSON i wszystkich pobieranych plików.
- Implementacja scalania `inheritsFrom` (biblioteki: loader + vanilla; argumenty: konkatenacja; `mainClass`: z dziecka).
- Ewaluator `rules` wspólny dla bibliotek i argumentów.
- Nie zakładać formatu `1.x.y` w kodzie (sortowanie, porównania).

## Otwarte pytania

- [ ] Które wersje MC chcemy wspierać? (prawdopodobnie tylko te, których używają paczki z VPS)
- [ ] Potwierdzić zmiany formatu w wersjach 26.x (nowa numeracja, brak obfuskacji, wymagana Java).

## Powiązane

- [Pliki gry](mc-game-files.md) — co pobrać na podstawie version JSON.
- [Proces uruchamiania](mc-launch-process.md) — jak z version JSON zbudować komendę.
- [Loadery modów](../03-modding/mod-loaders.md) — JSON-y dziedziczące (`inheritsFrom`).
