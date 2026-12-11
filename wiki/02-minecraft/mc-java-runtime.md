---
id: mc-java-runtime
title: Środowisko Java (JRE) dla gry
category: minecraft
status: draft
updated: 2026-12-11
depends_on: [mc-version-manifest]
related: [mc-launch-process, instance-settings]
sources: [https://minecraft.wiki/w/Tutorials/Update_Java, https://launchermeta.mojang.com/v1/products/java-runtime/2ec0cc96c44e5a76b9c8b7c39df7210883d12871/all.json, https://api.adoptium.net/q/swagger-ui/]
---

# Środowisko Java (JRE) dla gry

> **TL;DR:** Każda wersja MC wymaga konkretnej głównej wersji Javy (pole `javaVersion`). Launcher powinien sam
> pobierać właściwe JRE, żeby gracz nie musiał niczego instalować.

## Kontekst

Najczęstszy problem „nie działa mi Minecraft” to zła wersja Javy. Dla huba znajomych launcher musi to
całkowicie ukryć.

## Szczegóły

### Wymagania (orientacyjnie) ⚠️ do weryfikacji
| Wersje MC | Java |
|-----------|------|
| ≤ 1.16.5 | 8 (`jre-legacy`) |
| 1.17 | 16 (`java-runtime-alpha`) |
| 1.18 – 1.20.4 | 17 (`java-runtime-beta` / `-gamma`) |
| 1.20.5 – 1.21.x | 21 (`java-runtime-delta`) |
| 26.x | prawdopodobnie 25 — sprawdzić `javaVersion` w version JSON |

### Źródła JRE
1. **Runtime Mojang** — manifest wszystkich komponentów per platforma:
   `https://launchermeta.mojang.com/v1/products/java-runtime/2ec0cc96c44e5a76b9c8b7c39df7210883d12871/all.json`
   ⚠️ do weryfikacji. Struktura: `<platforma>` (`windows-x64`, `linux`, `mac-os-arm64`…) → `<component>` →
   `manifest.url` → lista plików (z `sha1`, flagą `executable`, linkami).
2. **Adoptium (Temurin) API** — `https://api.adoptium.net/v3/...`, archiwa zip/tar.gz.
3. Java zainstalowana w systemie (wykrywanie) — jako opcja zaawansowana.

### Sprawdzone w M1 (2026-12-11, `blop-core::java`)
- URL `all.json` powyżej działa. Klucze platform: `gamecore`, `linux`, `linux-i386`, `mac-os`, `mac-os-arm64`, `windows-arm64`, `windows-x64`, `windows-x86`.
  Komponenty (Linux, 2026-12): `java-runtime-alpha` (16), `-beta`/`-gamma` (17), `-delta` (21.0.13), `-epsilon` (25.0.5), `jre-legacy` (8u202).
  **Brak `linux` ARM** → fallback Adoptium.
- Wpis: `{manifest: {sha1, size, url}, version: {name, released}}`; manifest: `files: {ścieżka: {type: file|directory|link}}`,
  plik: `downloads.raw` (+ `lzma`) z `sha1/size/url` i `executable`; link: `target` względny. Pobieramy `raw`, linki odtwarzamy (Windows: kopia).
- 1.21.4: `javaVersion = {component: java-runtime-delta, majorVersion: 21}` — 137 plików, instalacja z weryfikacją sha1 ok. 10 s.
- Adoptium: `GET /v3/assets/latest/<major>/hotspot?architecture=x64&image_type=jre&os=linux|windows&vendor=eclipse` →
  `binary.package {name, link, checksum (sha256), size}`; Linux `.tar.gz`, Windows `.zip`, archiwum z jednym folderem głównym. Sprawdzone na Linuksie.

## Wpływ na launcher

- Domyślnie: automatyczne JRE wg `javaVersion.component` (lub `majorVersion` → Adoptium).
- Ustawienie per instancja: „własna ścieżka Javy” — [instance-settings](../04-launcher/instance-settings.md).
- Na Linux/macOS ustawić bit wykonywalności; na macOS uwaga na kwarantannę.

## Otwarte pytania

- [x] Źródło Javy → **runtime Mojanga**, awaryjnie **Adoptium (Temurin)** (2026-12-11, [ADR-0008](../01-project/decisions/ADR-0008.md)).
- [x] Czy wspieramy macOS ARM? → nie, macOS poza zakresem (2026-12-11).

## Powiązane

- [Manifest wersji](mc-version-manifest.md) — pole `javaVersion`.
- [Proces uruchamiania](mc-launch-process.md) — która Java uruchamia grę.
- [Ustawienia instancji](../04-launcher/instance-settings.md) — nadpisanie Javy przez gracza.
