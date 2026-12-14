---
id: glossary
title: Słownik pojęć
category: project
status: verified
updated: 2026-12-14
depends_on: []
related: [vision]
sources: [https://github.com/unmojang/drasl, https://support.modrinth.com/en/articles/8802351-modrinth-modpack-format-mrpack]
---

# Słownik pojęć

> **TL;DR:** Jednoznaczne definicje pojęć używanych w wiki i w kodzie. Gdy pojęcie jest niejasne — dopisz je tutaj.

## Kontekst

W świecie Minecrafta te same słowa znaczą różne rzeczy (np. „wersja” gry vs. wersja moda vs. wersja paczki).
Ten słownik ustala, co znaczą w tym projekcie.

## Szczegóły

| Pojęcie | Znaczenie w projekcie |
|---------|----------------------|
| **Paczka (modpack), paczka serwera** | Zdefiniowany na serwerze Blop zestaw: wersja MC + loader + mody + configi + domyślne ustawienia. Ma własną wersję. **W interfejsie nazywana „serwer”.** W kodzie `Pack`. |
| **Paczka lokalna** | Paczka utworzona przez gracza w launcherze (V-12): wersja MC + loader albo vanilla + zawartość z Modrinth; wersja MC i loader stałe od utworzenia. Leży w `<data>/local-packs/<id>/` (`pack.json`) — [ADR-0010](decisions/ADR-0010.md), [ADR-0015](decisions/ADR-0015.md). W UI „własna”. |
| **Kopia paczki** | Paczka lokalna utworzona z paczki serwera (F-33) albo duplikat paczki lokalnej (F-42) — **niezależna**, nie śledzi oryginału. |
| **Udostępnienie** | Paczka lokalna wysłana znajomemu przez hub (F-37): opis (projekty Modrinth z wersjami) + zip `config/`, ważne 7 dni; po „Dodaj” u odbiorcy powstaje niezależna kopia z pochodzeniem „Od: …” (F-46) — [ADR-0016](decisions/ADR-0016.md). |
| **Propozycja** | Paczka lokalna wysłana adminowi przez hub („Zaproponuj adminowi”, F-31); admin przegląda `blopctl pack proposals` i tworzy z niej źródło paczki `blopctl pack import`. |
| **Zawartość** | Mody, resourcepacki i shadery paczki lokalnej (zakładka „Zawartość”, panel „+ Dodaj zawartość”). |
| **Manifest paczki** | Plik JSON na serwerze opisujący wersję paczki serwera — [modpack-manifest](../03-modding/modpack-manifest.md); adresowany po sha256 ([ADR-0006](decisions/ADR-0006.md)). |
| **Katalog paczek** | `catalog.json` na serwerze z listą paczek (wskazuje na manifesty) i ogłoszeniami, podpisany Ed25519 ([ADR-0006](decisions/ADR-0006.md)). |
| **Źródło paczki** | Folder `packs-src/<id>/` admina z `pack.toml`, lockfile i `overrides/`, z którego `blopctl pack release` buduje manifest. |
| **Instancja** | Lokalna, zainstalowana kopia paczki serwera u gracza: `<data>/instances/<pack-id>/` z folderem gry `.minecraft` + ustawienia. |
| **Folder danych (`<data>`)** | Jeden folder launchera na Javę, pliki gry, instancje i paczki lokalne: `%APPDATA%\blop-launcher` / `~/.local/share/blop-launcher`; do przeniesienia (F-40) — [ADR-0008](decisions/ADR-0008.md). |
| **Loader** | Fabric / Forge (od 1.12.2) / NeoForge — obsługiwane przez launcher; Quilt nieobsługiwany — [mod-loaders](../03-modding/mod-loaders.md). Paczka lokalna może być też **vanilla** (bez loadera). |
| **Wersja gry** | Identyfikator wersji Minecraft, np. `1.21.1`, `26.1` — [mc-version-manifest](../02-minecraft/mc-version-manifest.md). |
| **Version JSON** | Plik opisujący jak uruchomić daną wersję (biblioteki, argumenty, assety). |
| **Assety** | Zasoby gry (dźwięki, języki) pobierane wg asset index. |
| **Natives** | Biblioteki natywne (LWJGL itp.) zależne od systemu. |
| **Konto Blop** | Konto gracza na serwerze kont Drasl właściciela (login + hasło, skin, peleryna), zakładane z kodem zaproszenia; służy do gry przez authlib-injector — [ADR-0003](decisions/ADR-0003.md), [drasl-auth-server](../02-minecraft/drasl-auth-server.md). |
| **Drasl** | Samodzielnie hostowany serwer kont zgodny z API Yggdrasil i authlib-injector (logowanie, skiny, peleryny). |
| **authlib-injector** | Agent Javy (`-javaagent:`) przekierowujący uwierzytelnianie gry i serwera gry na Drasl. |
| **Konto premium** | Konto Microsoft z zakupioną grą — [mc-auth-microsoft](../02-minecraft/mc-auth-microsoft.md); w Blop tylko jako przyszłe połączenie z kontem Blop (F-15, po 1.0.0). |
| **Konto offline** | Tylko nick, bez uwierzytelnienia — [mc-auth-offline](../02-minecraft/mc-auth-offline.md); launcher go nie oferuje (zastąpione kontem Blop). |
| **Kod / link zaproszenia** | Kod rejestracji konta Blop (`RequireInvite` w Drasl) albo link `blop://invite/<kod>` (F-14, F-18). |
| **blop-hub** | Usługa na serwerze Blop: znajomi, obecność online, zaproszenia do gry, zgłoszenia awarii, udostępnienia i propozycje — [ADR-0009](decisions/ADR-0009.md). |
| **`blopctl`** | Program admina na serwerze: instalacja, paczki (`pack`), ogłoszenia, gracze, kopie, serwer gry (`game`) — [ADR-0011](decisions/ADR-0011.md). |
| **Serwer gry** | Serwer Minecraft dla paczki, zarządzany przez `blopctl game`, logowanie kontami Blop — [ADR-0012](decisions/ADR-0012.md). |
| **Ogłoszenie** | Komunikat admina w podpisanym katalogu: globalny (Start) lub przypięty do paczki (F-34). |
| **„Dołącz” / zaproszenie do gry** | Start gry od razu połączonej z serwerem, na którym gra znajomy; zaproszenie „Zagraj ze mną” z zasobnika lub przycisku „Zaproś” (F-35, [ADR-0013](decisions/ADR-0013.md)). |
| **Quick Play** | Argument startu gry łączący od razu z serwerem (F-11, „Dołącz”) — [mc-launch-process](../02-minecraft/mc-launch-process.md). |
| **Overrides** | Pliki dokładane do instancji wprost (configi, resource packi) — [modpack-formats](../03-modding/modpack-formats.md). |
| **`.mrpack`** | Format modpacka Modrinth: zip z `modrinth.index.json` i folderami `overrides/`, `client-overrides/`, `server-overrides/`; import od 0.8.0 (F-47, [ADR-0018](decisions/ADR-0018.md)). |
| **Sync** | Doprowadzenie instancji do stanu z manifestu (dodaj, aktualizuj, usuń; automatycznie przy „Graj”) — [mod-sync](../04-launcher/mod-sync.md). |
| **ADR** | Architecture Decision Record — zapis decyzji w `01-project/decisions/`. |
| **R-xx / F-xx / N-xx** | ID wymagań funkcjonalnych / funkcji / wymagań niefunkcjonalnych. |

## Wpływ na launcher

- Nazewnictwo w kodzie odpowiada słownikowi: `Pack`, `Instance`, `Loader`, `Manifest`, `Catalog`; paczki lokalne w module `blop-core::local`, udostępnienia w `share`, hub w `hub`.

## Otwarte pytania

- [x] Słowo w UI → **„Serwer”** (EN: „Server”): „Serwery”, „Ustawienia serwera”, „Aktualizacja serwera” (2026-12-11). W kodzie i wiki zostaje `Pack`/„paczka” (model danych), UI pokazuje „serwer”. Paczki lokalne w UI to „paczki” („Twoje paczki”, „Nowa paczka”) z dopiskiem „własna” u znajomych.

## Powiązane

- [Wizja](vision.md) — kontekst pojęć.
