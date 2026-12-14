---
id: mc-version-manifest
title: Manifest wersji i version JSON
category: minecraft
status: verified
updated: 2026-12-14
depends_on: []
related: [mc-game-files, mc-launch-process, mod-loaders]
sources: [https://piston-meta.mojang.com/mc/game/version_manifest_v2.json, https://minecraft.wiki/w/Client.json, https://minecraft.wiki/w/Java_Edition_26.1, https://piston-meta.mojang.com/v1/packages/3a6156214e8e872d28b5b9e8a0ec6d668db7508c/26.4.json, https://piston-meta.mojang.com/v1/packages/0cf08675e8ca56593f47d784776cb6cd39d1fde6/1.21.11.json, https://piston-meta.mojang.com/v1/packages/832d95b9f40699d4961394dcf6cf549e65f15dc5/1.12.2.json, https://raw.githubusercontent.com/PrismLauncher/PrismLauncher/develop/launcher/minecraft/Rule.cpp]
---

# Manifest wersji i version JSON

> **TL;DR:** Mojang publikuje listę wszystkich wersji (`version_manifest_v2.json`), a każda wersja ma własny
> „version JSON” opisujący biblioteki, assety, argumenty i wymaganą Javę. To fundament instalacji i uruchamiania gry.
> Od 26.1 wersje mają numerację `rok.drop[.hotfix]`, brak obfuskacji i nową sekcję `arguments.default-user-jvm`.

## Kontekst

Launcher nie „zna” wersji gry na sztywno — pobiera je z metadanych Mojang. Loadery modów
([mod-loaders](../03-modding/mod-loaders.md)) dostarczają własne version JSON-y, które **dziedziczą** z vanilla.

## Szczegóły

### Manifest wersji (sprawdzone na żywym pliku 2026-12-14)
- URL: `https://piston-meta.mojang.com/mc/game/version_manifest_v2.json`
- `latest.release`, `latest.snapshot` (stan 2026-12-14: `26.4` / `26.4.1-rc-1`).
- `versions[]` (od najnowszych): `id`, `type` (`release` | `snapshot` | `old_beta` | `old_alpha` — tylko te 4 wartości
  występują), `url` (version JSON pod `piston-meta.mojang.com/v1/packages/<sha1>/<id>.json`), `time`, `releaseTime`,
  `sha1` (hash version JSON — tylko w v2), `complianceLevel`.
- Kandydaci do wydań (`-pre`, `-rc`) i snapshoty 26.x (`26.1-snapshot-1`) mają `type: snapshot`.

### Version JSON (najważniejsze pola)
| Pole | Opis |
|------|------|
| `id`, `type`, `mainClass` | identyfikator, typ, klasa startowa (`net.minecraft.client.main.Main` — także w 1.12.2 i 26.4) |
| `inheritsFrom` | (w JSON-ach loaderów) wersja bazowa, z którą trzeba scalić dane |
| `arguments.game` / `arguments.jvm` | argumenty (od 17w43a / 1.13) — stringi lub obiekty `{rules, value}`, `value` = string lub lista |
| `arguments.default-user-jvm` | **od 26.1-snapshot-2**: domyślne wartości pola „własne argumenty JVM” launchera (RAM, GC) — zob. niżej |
| `minecraftArguments` | argumenty gry w starszych wersjach (<1.13), jeden string (1.12.2: brak `arguments`) |
| `assets`, `assetIndex` | `assetIndex`: `id`, `url`, `sha1`, `size`, `totalSize`; od 1.21.x `id` to liczba-string (`"29"`, `"36"`) |
| `downloads` | `client` (`url`, `sha1`, `size`), `server`; `client_mappings`/`server_mappings` **tylko do 1.21.11** — 26.x nie jest obfuskowane |
| `libraries[]` | `name` (Maven), `downloads.artifact`, `rules`; do 1.19-pre1 także `natives` + `downloads.classifiers` + `extract` — zob. [mc-game-files](mc-game-files.md) |
| `javaVersion` | `component` (np. `java-runtime-epsilon`) i `majorVersion` — zob. [mc-java-runtime](mc-java-runtime.md) |
| `logging.client` | `argument` (`-Dlog4j.configurationFile=${path}`), `file` (`id`, `sha1`, `size`, `url`), `type: log4j2-xml`; plik `client-1.21.2.xml` od 24w37a |
| `complianceLevel` | `0` do 1.16.4-pre2, potem `1`; `0` = oficjalny launcher ostrzega o braku funkcji bezpieczeństwa gracza |
| `minimumLauncherVersion` | 21 od 17w43b (1.12.2: 18) — dla nas bez znaczenia |
| `time`, `releaseTime` | daty |

### Reguły (`rules`)
Lista `{action: allow|disallow, os: {...}, features: {...}}`. Brak `rules` → element obowiązuje. Inaczej decyduje
**ostatnia pasująca** reguła; gdy żadna nie pasuje → element pominięty (tak działa Prism `Rule.cpp`: niepasująca
reguła „defer”, i nasz `meta::rules`).
- `os.name`: `windows` | `osx` | `linux`; `os.arch`: w praktyce tylko `x86`; `os.version`: regex na `os.version`
  (stare reguły macOS).
- **Nowe w 26.1-snapshot-2**: w `default-user-jvm` reguły mają `os.versionRange: {min?, max?}` (np. Windows
  `10.0.17134` jako granica ZGC vs G1GC).
- `features` (w `arguments.game`): `is_demo_user`, `has_custom_resolution`, `has_quick_plays_support`,
  `is_quick_play_singleplayer`, `is_quick_play_multiplayer`, `is_quick_play_realms` — wartości ustala launcher.

### `arguments.default-user-jvm` (26.x)
Podpowiedź Mojanga dla pola „argumenty JVM” w launcherze, a nie argumenty obowiązkowe. 26.1: `-Xms2G -Xmx4G`,
`-XX:+UseCompactObjectHeaders -XX:+AlwaysPreTouch -XX:+UseStringDeduplication`, `-XX:+UseZGC` (Linux/macOS/Windows
≥ 10.0.17134) albo zestaw G1GC (starszy Windows). 26.4: zamiast `-Xms/-Xmx` → `-XX:ErgoHeapSizeLimit=4G
-XX:MaxRAMPercentage=25`.

### Numeracja wersji
Od 26.1 (marzec 2026) format `rok.drop.hotfix` (`26.1`, `26.1.2`, `26.4`), snapshoty `26.1-snapshot-N`, RC `26.4.1-rc-1`.
Ostatnia wersja starego schematu: `1.21.11` (2025-12-09). Launcher nie powinien parsować numerów semantycznie —
porównuje po `releaseTime` lub kolejności w manifeście.

### Zgodność z kodem (`blop-core::meta`, stan 2026-12-14)
- `VersionManifest::fetch` pobiera manifest **za każdym razem** (bez TTL), przy błędzie sieci używa kopii z
  `shared/versions/version_manifest_v2.json`. `install_vanilla` weryfikuje `sha1` version JSON.
- `VersionJson` czyta `arguments.game`/`jvm`; **`default-user-jvm` jest ignorowane** (nieznane pole), podobnie `OsRule`
  nie zna `versionRange` — gdyby kiedyś stosować `default-user-jvm`, obie reguły GC zostałyby dopasowane na Windows.
- `merge_onto`: biblioteki dziecka pierwsze i wygrywają (klucz `group:artifact[:classifier]`), argumenty rodzica +
  dziecka, pola skalarne z dziecka — zgodnie z opisem niżej.

## Wpływ na launcher

- Manifest: fetch z fallbackiem na cache (zaimplementowane; TTL nie jest potrzebny przy jednym pobraniu na „Graj”).
- Weryfikacja `sha1` version JSON i wszystkich pobieranych plików.
- Scalanie `inheritsFrom` (biblioteki: loader + vanilla; argumenty: konkatenacja; `mainClass`: z dziecka).
- Ewaluator `rules` wspólny dla bibliotek i argumentów; przy obsłudze `default-user-jvm` dodać `os.versionRange`.
- Nie zakładać formatu `1.x.y` w kodzie (sortowanie, porównania); asset index `id` też nie jest wersją gry.
- 26.x nie ma `client_mappings` — nie zakładać ich obecności (np. w narzędziach do crash-logów).

## Otwarte pytania

- [ ] Które wersje MC chcemy wspierać? (prawdopodobnie tylko te, których używają paczki z VPS)
- [x] Zmiany formatu w 26.x → potwierdzone: numeracja `rok.drop`, brak obfuskacji (brak `client_mappings`), Java 25
  (`java-runtime-epsilon`), nowe `arguments.default-user-jvm` z `os.versionRange` (2026-12-14).
- [ ] Czy launcher ma używać `default-user-jvm` jako domyślnych argumentów JVM paczki, gdy manifest paczki ich nie
  podaje (zamiast własnych domyślnych RAM/GC)? Jeśli tak — `-Xmx` z `default-user-jvm` koliduje z naszym `-Xmx` z ustawień.

## Powiązane

- [Pliki gry](mc-game-files.md) — co pobrać na podstawie version JSON.
- [Proces uruchamiania](mc-launch-process.md) — jak z version JSON zbudować komendę.
- [Loadery modów](../03-modding/mod-loaders.md) — JSON-y dziedziczące (`inheritsFrom`).
