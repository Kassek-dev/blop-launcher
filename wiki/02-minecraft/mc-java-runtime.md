---
id: mc-java-runtime
title: Środowisko Java (JRE) dla gry
category: minecraft
status: verified
updated: 2026-12-14
depends_on: [mc-version-manifest]
related: [mc-launch-process, instance-settings]
sources: [https://minecraft.wiki/w/Client.json, https://minecraft.wiki/w/Java_Edition_26.1, https://launchermeta.mojang.com/v1/products/java-runtime/2ec0cc96c44e5a76b9c8b7c39df7210883d12871/all.json, https://piston-meta.mojang.com/v1/packages/1542ae0944a9b62cf4333cb1b70df183f8296953/manifest.json, https://piston-meta.mojang.com/mc/game/version_manifest_v2.json, https://api.adoptium.net/q/swagger-ui/]
---

# Środowisko Java (JRE) dla gry

> **TL;DR:** Każda wersja MC wymaga konkretnej głównej wersji Javy (pole `javaVersion`: `component` + `majorVersion`).
> Launcher sam pobiera właściwe JRE z manifestu runtime Mojanga (fallback Adoptium), żeby gracz nie musiał niczego
> instalować. 26.x wymaga Javy 25 (`java-runtime-epsilon`).

## Kontekst

Najczęstszy problem „nie działa mi Minecraft” to zła wersja Javy. Dla huba znajomych launcher musi to
całkowicie ukryć.

## Szczegóły

### Wymagania (`javaVersion` w version JSON)
Źródło: minecraft.wiki Client.json + sprawdzenie version JSON-ów (2026-12-14). Pole `javaVersion` dodano w 20w45a,
ale Mojang uzupełnił je wstecznie — ma je nawet 1.12.2 (`jre-legacy`, 8).

| Wersje MC (pierwsza → ostatnia) | `component` | `majorVersion` |
|-----------|------|------|
| ≤ 1.16.5 (do 21w18a) | `jre-legacy` | 8 |
| 1.17 – 1.17.1 (21w19a – 1.18-pre1) | `java-runtime-alpha` | 16 |
| 1.18 – 1.18.2 (1.18-pre2 – 22w17a) | `java-runtime-beta` | 17 |
| 1.19 – 1.20.4 (22w18a – 24w13a) | `java-runtime-gamma` | 17 |
| 1.20.5 – 1.21.11 (24w14a – 1.21.11) | `java-runtime-delta` | 21 |
| 26.1+ (od 26.1-snapshot-1; 26.4 też) | `java-runtime-epsilon` | 25 |

Zakresy pośrednie wg minecraft.wiki („until …”); punkty graniczne sprawdzone na plikach: 1.16.5=8, 1.17=16,
1.18/1.18.2/22w17a=beta 17, 1.19=gamma 17, 24w13a=gamma 17, 24w14a/1.20.5=delta 21, 1.21.11=delta 21, 26.1/26.4=epsilon 25.
Oficjalny launcher dla 26.1 dostarcza Microsoft Build of OpenJDK 25 (minecraft.wiki Java Edition 26.1).

### Źródła JRE
1. **Runtime Mojang** — indeks wszystkich komponentów per platforma:
   `https://launchermeta.mojang.com/v1/products/java-runtime/2ec0cc96c44e5a76b9c8b7c39df7210883d12871/all.json`
   (działa, 2026-12-14; ten sam stały URL używa oficjalny launcher i większość launcherów open-source — Mojang go
   nie dokumentuje publicznie, więc to kontrakt nieformalny).
2. **Adoptium (Temurin) API** — `https://api.adoptium.net/v3/...`, archiwa zip/tar.gz.
3. Java zainstalowana w systemie (wykrywanie) — jako opcja zaawansowana.

### Struktura `all.json` (sprawdzone 2026-12-14)
- Klucze platform: `gamecore`, `linux`, `linux-i386`, `mac-os`, `mac-os-arm64`, `windows-arm64`, `windows-x64`, `windows-x86`.
- Komponenty: `java-runtime-alpha`, `-beta`, `-gamma`, `-gamma-snapshot`, `-delta`, `-epsilon`, `jre-legacy`,
  `minecraft-java-exe` (tylko Windows x64). Każdy to **lista** (0 lub 1 wpis).
- Wpis: `{availability: {group, progress}, manifest: {sha1, size, url}, version: {name, released}}`.
- Wersje (2026-11-30): `linux`/`windows-x64` — alpha `16.0.1.9.1`, beta i gamma `17.0.21.1-1`, delta `21.0.13.1-1`,
  epsilon `25.0.5.1-1`; `jre-legacy`: Linux `8u202`, Windows `8u51-cacert462b08`.
- **Luki**: `windows-arm64` nie ma `jre-legacy`, alpha ani beta; `linux-i386` ma tylko `jre-legacy`;
  **brak klucza dla Linux ARM** → w tych przypadkach fallback Adoptium.

### Manifest pojedynczego runtime
`files: {ścieżka: {type: file|directory|link}}`; `file`: `downloads.raw` (+ opcjonalnie `lzma`) z `sha1/size/url`
oraz `executable`; `link`: `target` względny (np. epsilon Linux: 148 plików, 205 linków, 82 katalogi).

### Adoptium (sprawdzone w M1)
`GET /v3/assets/latest/<major>/hotspot?architecture=x64&image_type=jre&os=linux|windows&vendor=eclipse` →
`binary.package {name, link, checksum (sha256), size}`; Linux `.tar.gz`, Windows `.zip`, archiwum z jednym folderem
głównym. Sprawdzone na Linuksie.

### Zgodność z kodem (`blop-core::java`, stan 2026-12-14)
- `mojang::platform()` mapuje system na klucz `all.json` (Linux ARM → brak → Adoptium); `ensure_java` przechodzi na
  Adoptium `majorVersion` przy `Error::Java` (brak platformy lub pusty komponent, np. `windows-arm64` + `jre-legacy`).
- Pobierany jest tylko `raw` (bez `lzma`), linki: symlink na Unix, kopia na Windows; instalacja w
  `runtimes/<component>/`, plik `.version` oznacza kompletność; na Windows uruchamiany `javaw.exe`.
- `install_vanilla`: brak `javaVersion` → `jre-legacy`/8 (w praktyce nie występuje dla wersji ≥ 1.12.2).
- Pole `availability` jest ignorowane — zgodne z działaniem (nie wpływa na pobieranie).

## Wpływ na launcher

- Domyślnie: automatyczne JRE wg `javaVersion.component` (lub `majorVersion` → Adoptium).
- Ustawienie per instancja: „własna ścieżka Javy” — [instance-settings](../04-launcher/instance-settings.md).
- Na Linux ustawić bit wykonywalności (`executable`); macOS poza zakresem.
- Paczki 26.x wymagają Javy 25 — Adoptium ma Temurin 25, więc fallback działa także na Linux ARM ⚠️ do weryfikacji
  (nie testowano `major=25` na ARM).
- Pobieranie `lzma` zmniejszyłoby transfer, ale wymaga dekompresji LZMA — opcjonalna optymalizacja.

## Otwarte pytania

- [x] Źródło Javy → **runtime Mojanga**, awaryjnie **Adoptium (Temurin)** (2026-12-11, [ADR-0008](../01-project/decisions/ADR-0008.md)).
- [x] Czy wspieramy macOS ARM? → nie, macOS poza zakresem (2026-12-11).
- [ ] Aktualizacja runtime: kod pobiera ponownie, gdy `.version` ≠ `version.name` z `all.json` (np. 17.0.21 → 17.0.22).
  Czy takie ponowne pobranie przy „Graj” (bez pytania gracza) jest akceptowalne?
- [ ] Czy wspieramy Windows ARM dla paczek ≤ 1.18.2 (wymaga Adoptium 8/16/17 na `aarch64` — Temurin 8 dla Windows
  ARM może nie istnieć)?

## Powiązane

- [Manifest wersji](mc-version-manifest.md) — pole `javaVersion`.
- [Proces uruchamiania](mc-launch-process.md) — która Java uruchamia grę.
- [Ustawienia instancji](../04-launcher/instance-settings.md) — nadpisanie Javy przez gracza.
