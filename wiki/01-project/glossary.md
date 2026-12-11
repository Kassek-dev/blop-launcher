---
id: glossary
title: Słownik pojęć
category: project
status: draft
updated: 2026-12-11
depends_on: []
related: [vision]
sources: []
---

# Słownik pojęć

> **TL;DR:** Jednoznaczne definicje pojęć używanych w wiki i w kodzie. Gdy pojęcie jest niejasne — dopisz je tutaj.

## Kontekst

W świecie Minecrafta te same słowa znaczą różne rzeczy (np. „wersja” gry vs. wersja moda vs. wersja paczki).
Ten słownik ustala, co znaczą w tym projekcie.

## Szczegóły

| Pojęcie | Znaczenie w projekcie |
|---------|----------------------|
| **Paczka (modpack)** | Zdefiniowany na VPS zestaw: wersja MC + loader + mody + configi + domyślne ustawienia. Ma własną wersję. **W interfejsie nazywana „serwer”.** |
| **Manifest paczki** | Plik JSON na VPS opisujący paczkę — [modpack-manifest](../03-modding/modpack-manifest.md). |
| **Katalog paczek** | Plik JSON na VPS z listą dostępnych paczek (wskazuje na manifesty). |
| **Instancja** | Lokalna, zainstalowana kopia paczki u gracza (folder gry + ustawienia). |
| **Loader** | Fabric / Quilt / Forge / NeoForge — [mod-loaders](../03-modding/mod-loaders.md). |
| **Wersja gry** | Identyfikator wersji Minecraft, np. `1.21.1`, `26.1` — [mc-version-manifest](../02-minecraft/mc-version-manifest.md). |
| **Version JSON** | Plik opisujący jak uruchomić daną wersję (biblioteki, argumenty, assety). |
| **Assety** | Zasoby gry (dźwięki, języki) pobierane wg asset index. |
| **Natives** | Biblioteki natywne (LWJGL itp.) zależne od systemu. |
| **Konto premium** | Konto Microsoft z zakupioną grą — [mc-auth-microsoft](../02-minecraft/mc-auth-microsoft.md). |
| **Konto offline** | Tylko nick, bez uwierzytelnienia — [mc-auth-offline](../02-minecraft/mc-auth-offline.md). |
| **Overrides** | Pliki dokładane do instancji wprost (configi, resource packi) — [modpack-formats](../03-modding/modpack-formats.md). |
| **Sync** | Doprowadzenie instancji do stanu z manifestu — [mod-sync](../04-launcher/mod-sync.md). |
| **ADR** | Architecture Decision Record — zapis decyzji w `01-project/decisions/`. |
| **R-xx / F-xx / N-xx** | ID wymagań funkcjonalnych / funkcji / wymagań niefunkcjonalnych. |

## Wpływ na launcher

- Nazewnictwo w kodzie powinno odpowiadać słownikowi (`Modpack`, `Instance`, `Loader`, `Manifest`…).

## Otwarte pytania

- [x] Słowo w UI → **„Serwer”** (EN: „Server”): „Serwery”, „Ustawienia serwera”, „Aktualizacja serwera” (2026-12-11). W kodzie i wiki zostaje `Pack`/„paczka” (model danych), UI pokazuje „serwer”.

## Powiązane

- [Wizja](vision.md) — kontekst pojęć.
