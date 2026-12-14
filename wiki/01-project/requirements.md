---
id: requirements
title: Wymagania
category: project
status: draft
updated: 2026-12-13
depends_on: [vision]
related: [features, mvp, ADR-0010]
sources: []
---

# Wymagania

> **TL;DR:** Lista wymagań z identyfikatorami `R-xx`, zebrana z założeń właściciela. Funkcje
> ([features](../07-product/features.md)) i MVP ([mvp](../07-product/mvp.md)) odwołują się do tych ID.

## Kontekst

Wymagania są punktem odniesienia dla wszystkich kolejnych etapów. Każda funkcja powinna wskazywać, które
wymaganie realizuje; każde wymaganie powinno mieć co najmniej jedną funkcję.

## Szczegóły

### Wymagania funkcjonalne (od właściciela, 2026-12-11)

| ID | Wymaganie | Źródło wiedzy |
|----|-----------|---------------|
| R-01 | Obsługa wyłącznie **Minecraft: Java Edition** | [mc-version-manifest](../02-minecraft/mc-version-manifest.md) |
| R-02 | Logowanie kontem **premium (Microsoft)** | [mc-auth-microsoft](../02-minecraft/mc-auth-microsoft.md) |
| R-03 | Obsługa kont **non-premium (offline)** | [mc-auth-offline](../02-minecraft/mc-auth-offline.md) |
| R-04 | Gracz po instalacji **wybiera paczkę modów i gra** (hub dla znajomych) | [views](../07-product/views.md) |
| R-05 | Lista paczek i modów **pobierana z VPS właściciela** (manifest JSON) | [modpack-manifest](../03-modding/modpack-manifest.md) |
| R-06 | Pobieranie modów przez **Modrinth / CurseForge** (preferowane) lub bezpośrednio z VPS | [modrinth-api](../03-modding/modrinth-api.md), [curseforge-api](../03-modding/curseforge-api.md) |
| R-07 | **Aktualizacja modów** w paczce na podstawie manifestu z serwera (dodaj/aktualizuj/usuń) | [mod-sync](../04-launcher/mod-sync.md) |
| R-08 | **Ustawienia per paczka**: RAM, dodatkowe opcje (argumenty JVM itd.) | [instance-settings](../04-launcher/instance-settings.md) |
| R-09 | **Samoaktualizacja launchera** z GitHub Releases | [self-update](../04-launcher/self-update.md) |
| R-10 | Wszystkie pliki projektu lokalne, w folderze repo | [CLAUDE.md](../../CLAUDE.md) |
| R-11 | Konta non-premium jako **konta Blop na własnym serwerze kont (Drasl, Yggdrasil)** na VPS — z hasłem i skinami; launcher wstrzykuje authlib-injector (discovery 2026-12-11) | [mc-auth-offline](../02-minecraft/mc-auth-offline.md) |
| R-12 | Obsługa loaderów **Fabric, Forge (od 1.12.2) i NeoForge** (discovery 2026-12-11) | [mod-loaders](../03-modding/mod-loaders.md) |
| R-13 | Możliwość **połączenia konta Blop z kontem Microsoft** (logowanie przez Microsoft, jak w Modrinth) (discovery 2026-12-11) | [drasl-auth-server](../02-minecraft/drasl-auth-server.md) |
| R-14 | Konta Blop zakładane wyłącznie z **kodem zaproszenia** od właściciela (discovery 2026-12-11) | [drasl-auth-server](../02-minecraft/drasl-auth-server.md) |
| R-15 | Nowa wersja paczki instalowana **automatycznie przy „Graj”**, gracz widzi changelog (discovery 2026-12-11) | [mod-sync](../04-launcher/mod-sync.md) |
| R-17 | Logi i crash reporty gry można wysłać na VPS właściciela (discovery 2026-12-11) | [vps-server](../08-architecture/vps-server.md) |
| R-18 | Interfejs w języku **polskim i angielskim** (discovery 2026-12-11) | [app-structure](../08-architecture/app-structure.md) |
| R-19 | **Lokalne środowisko Docker symulujące VPS** (hosting paczek, Drasl, pack-builder, testowy serwer MC) do pracy i testów (discovery MVP 2026-12-11) | [vps-server](../08-architecture/vps-server.md) |
| R-20 | Gracz może tworzyć **lokalne paczki**: wersja MC + loader (Fabric/NeoForge/Forge albo vanilla) + mody, resourcepacki i shadery z Modrinth, z grą w singlu i na dowolnym serwerze, także jako kopia paczki serwera; może je zaproponować adminowi; znajomi widzą grę w lokalnej paczce. Bez importu .mrpack/zip (discovery 2026-12-12, [ADR-0010](decisions/ADR-0010.md)) → od 0.8.0 **import `.mrpack`** z pliku i z Modrinth, tylko pliki z Modrinth (F-47, 2026-12-14) | [modrinth-api](../03-modding/modrinth-api.md) |
| R-21 | Admin publikuje **ogłoszenia** w launcherze: globalne (ekran Start) i przypięte do paczki, z poziomem ważności i datą wygaśnięcia, podpisane jak katalog (discovery 2026-12-12) | [vps-server](../08-architecture/vps-server.md) |
| R-23 | Serwer gry na paczkę zarządzany przez `blopctl game` (logowanie kontami Blop, mody z paczki + tylko-serwerowe, aktualizacja przy wydaniu paczki z odliczaniem, kopie świata, konsola, whitelista, operatorzy, ustawienia, statystyki, pre-generacja; mapa świata dla zalogowanych) — discovery 2026-12-12, ADR-0012 | [vps-server](../08-architecture/vps-server.md) |
| R-22 | Serwer Blop instaluje się **jedną komendą z kreatorem** (pytania zamiast edycji plików) i jest zarządzany programem **`blopctl`** (komendy, pomoc, podpowiadanie, diagnoza `doctor`, aktualizacje, paczki, gracze, kopie, serwer gry); na serwer nie trafia kod launchera (discovery 2026-12-12, ADR-0011) | [vps-server](../08-architecture/vps-server.md) |
| R-16 | ~~Launcher obsługuje **wyłącznie paczki z VPS** — bez czystej vanilli, własnych modów i importu paczek (discovery 2026-12-11)~~ → zmienione 2026-12-12 na R-20 ([ADR-0010](decisions/ADR-0010.md)) | [vision](vision.md) |

### Wymagania niefunkcjonalne (wstępne)

| ID | Wymaganie |
|----|-----------|
| N-01 | Systemy: **Windows i Linux**; macOS poza zakresem (discovery 2026-12-11) |
| N-02 | Integralność: każdy pobrany plik weryfikowany hashem (sha1/sha512) |
| N-03 | Odporność: przerwane pobieranie da się wznowić, launcher nie psuje instancji przy błędzie |
| N-04 | Bezpieczeństwo: tokeny kont w bezpiecznym magazynie systemowym; brak sekretów w repo |
| N-05 | Wydajność: równoległe pobieranie, cache plików współdzielonych między paczkami |

## Wpływ na launcher

- Każdy nowy pomysł z pętli Q&A ([discovery](../07-product/features.md)) dostaje ID `F-xx` i link do `R-xx`.
- Nowe wymagania dopisujemy tutaj z datą i źródłem (kto zgłosił).

## Otwarte pytania

- [x] N-01: na jakich systemach grają znajomi? → Windows + Linux, bez macOS (2026-12-11)
- [x] Czy paczki mogą być prywatne? → **nie, wszyscy zalogowani widzą wszystkie** (2026-12-11).
- [x] Wiele kont → po MVP (F-12, ADR-0005).

## Powiązane

- [Wizja](vision.md) — skąd biorą się wymagania.
- [Funkcjonalności](../07-product/features.md) — realizacja wymagań.
- [MVP](../07-product/mvp.md) — które wymagania wchodzą w pierwszą wersję.
