---
id: mc-java-runtime
title: Środowisko Java (JRE) dla gry
category: minecraft
status: draft
updated: 2026-12-11
depends_on: [mc-version-manifest]
related: [mc-launch-process, instance-settings]
sources: [https://minecraft.wiki/w/Tutorials/Update_Java]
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
