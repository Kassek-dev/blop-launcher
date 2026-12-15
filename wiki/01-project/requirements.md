---
id: requirements
title: Wymagania
category: project
status: verified
updated: 2026-12-14
depends_on: [vision]
related: [features, mvp, ADR-0010]
sources: [https://github.com/Kassek-dev/blop-launcher/releases, https://github.com/unmojang/drasl, https://support.modrinth.com/en/articles/8802351-modrinth-modpack-format-mrpack]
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
| R-02 | Logowanie kontem **premium (Microsoft)** — wg [ADR-0003](decisions/ADR-0003.md) realizowane przez R-13 (połączenie konta Blop z Microsoft, po 1.0.0); bez bezpośredniego logowania MS do gry | [mc-auth-microsoft](../02-minecraft/mc-auth-microsoft.md) |
| R-03 | Obsługa kont **non-premium (offline)** — realizowane przez konta Blop (R-11), nie przez czyste konta offline | [mc-auth-offline](../02-minecraft/mc-auth-offline.md) |
| R-04 | Gracz po instalacji **wybiera paczkę modów i gra** (hub dla znajomych) | [views](../07-product/views.md) |
| R-05 | Lista paczek i modów **pobierana z VPS właściciela** (manifest JSON) | [modpack-manifest](../03-modding/modpack-manifest.md) |
| R-06 | Pobieranie modów przez **Modrinth / CurseForge** (preferowane) lub bezpośrednio z VPS — stan 0.7.0: Modrinth i pliki z serwera; CurseForge jest w formacie manifestu, ale `blopctl pack add` go odrzuca (brak klucza API) | [modrinth-api](../03-modding/modrinth-api.md), [curseforge-api](../03-modding/curseforge-api.md) |
| R-07 | **Aktualizacja modów** w paczce na podstawie manifestu z serwera (dodaj/aktualizuj/usuń) | [mod-sync](../04-launcher/mod-sync.md) |
| R-08 | **Ustawienia per paczka**: RAM, dodatkowe opcje (argumenty JVM itd.) | [instance-settings](../04-launcher/instance-settings.md) |
| R-09 | **Samoaktualizacja launchera** z GitHub Releases | [self-update](../04-launcher/self-update.md) |
| R-10 | Wszystkie pliki projektu lokalne, w folderze repo | [CLAUDE.md](../../CLAUDE.md) |
| R-11 | Konta non-premium jako **konta Blop na własnym serwerze kont (Drasl, Yggdrasil)** na VPS — z hasłem i skinami; launcher wstrzykuje authlib-injector (discovery 2026-12-11) | [mc-auth-offline](../02-minecraft/mc-auth-offline.md) |
| R-12 | Obsługa loaderów **Fabric, Forge (od 1.12.2) i NeoForge** (discovery 2026-12-11) — Fabric i NeoForge od MVP, Forge od 0.5.0 | [mod-loaders](../03-modding/mod-loaders.md) |
| R-13 | Możliwość **połączenia konta Blop z kontem Microsoft** (logowanie przez Microsoft, jak w Modrinth) (discovery 2026-12-11) | [drasl-auth-server](../02-minecraft/drasl-auth-server.md) |
| R-14 | Konta Blop zakładane wyłącznie z **kodem zaproszenia** od właściciela (discovery 2026-12-11) | [drasl-auth-server](../02-minecraft/drasl-auth-server.md) |
| R-15 | Nowa wersja paczki instalowana **automatycznie przy „Graj”**, gracz widzi changelog (discovery 2026-12-11); od 1.0.1 osobny przycisk „Zaktualizuj” (właściciel 2026-12-15, F-54) | [mod-sync](../04-launcher/mod-sync.md) |
| R-17 | Logi i crash reporty gry można wysłać na VPS właściciela (discovery 2026-12-11) | [vps-server](../08-architecture/vps-server.md) |
| R-18 | Interfejs w języku **polskim i angielskim** (discovery 2026-12-11) | [app-structure](../08-architecture/app-structure.md) |
| R-19 | **Lokalne środowisko Docker symulujące VPS** (hosting paczek, Drasl, pack-builder, testowy serwer MC) do pracy i testów (discovery MVP 2026-12-11); dziś `server/dev.sh`, pack-builder (TS) zastąpiony w 0.5.0 przez `blopctl pack` (`./dev.sh pack`) | [vps-server](../08-architecture/vps-server.md) |
| R-20 | Gracz może tworzyć **lokalne paczki**: wersja MC + loader (Fabric/NeoForge/Forge albo vanilla) + mody, resourcepacki i shadery z Modrinth, z grą w singlu i na dowolnym serwerze, także jako kopia paczki serwera; może je zaproponować adminowi; znajomi widzą grę w lokalnej paczce. Bez importu .mrpack/zip (discovery 2026-12-12, [ADR-0010](decisions/ADR-0010.md)) → od 0.8.0 **import `.mrpack`** z pliku i z Modrinth, tylko pliki z Modrinth (F-47, 2026-12-14) | [modrinth-api](../03-modding/modrinth-api.md) |
| R-21 | Admin publikuje **ogłoszenia** w launcherze: globalne (ekran Start) i przypięte do paczki, z poziomem ważności i datą wygaśnięcia, podpisane jak katalog (discovery 2026-12-12) | [vps-server](../08-architecture/vps-server.md) |
| R-23 | Serwer gry na paczkę zarządzany przez `blopctl game` (logowanie kontami Blop, mody z paczki + tylko-serwerowe, aktualizacja przy wydaniu paczki z odliczaniem, kopie świata, konsola, whitelista, operatorzy, ustawienia, statystyki, pre-generacja; ~~mapa świata dla zalogowanych~~ — odrzucona 2026-12-12, F-39) — discovery 2026-12-12, [ADR-0012](decisions/ADR-0012.md) | [vps-server](../08-architecture/vps-server.md) |
| R-22 | Serwer Blop instaluje się **jedną komendą z kreatorem** (pytania zamiast edycji plików) i jest zarządzany programem **`blopctl`** (komendy, pomoc, podpowiadanie, diagnoza `doctor`, aktualizacje, paczki, gracze, kopie, serwer gry); na serwer nie trafia kod launchera (discovery 2026-12-12, [ADR-0011](decisions/ADR-0011.md)) | [vps-server](../08-architecture/vps-server.md) |
| R-16 | ~~Launcher obsługuje **wyłącznie paczki z VPS** — bez czystej vanilli, własnych modów i importu paczek (discovery 2026-12-11)~~ → zmienione 2026-12-12 na R-20 ([ADR-0010](decisions/ADR-0010.md)) | [vision](vision.md) |
| R-24 | Admin zarządza serwerem Blop także przez **panel www** (`admin.<domena>`, konto admina Blop, komputer i telefon): gracze, zaproszenia, paczki, ogłoszenia, galeria, serwery gry; rzadkie operacje techniczne zostają w `blopctl` (discovery 2026-12-14) | [ADR-0019](decisions/ADR-0019.md) |

### Wymagania niefunkcjonalne (wstępne)

| ID | Wymaganie |
|----|-----------|
| N-01 | Systemy: **Windows i Linux**; macOS poza zakresem (discovery 2026-12-11) |
| N-02 | Integralność: każdy pobrany plik weryfikowany hashem (sha1/sha512) |
| N-03 | Odporność: przerwane pobieranie da się wznowić, launcher nie psuje instancji przy błędzie |
| N-04 | Bezpieczeństwo: tokeny kont w bezpiecznym magazynie systemowym; brak sekretów w repo |
| N-05 | Wydajność: równoległe pobieranie, cache plików współdzielonych między paczkami |

### Stan realizacji (wydanie 0.7.0, 2026-12-14)
| Wymaganie | Stan | Gdzie |
|-----------|------|-------|
| R-01, R-04, R-05, R-07, R-08, R-09, R-15, R-18, R-19 | ✅ od MVP (0.1.x) | [mvp](../07-product/mvp.md) |
| R-02, R-13 | ⏳ po 1.0.0 (F-15, F-16) | [ADR-0018](decisions/ADR-0018.md) pkt 9 |
| R-03, R-11, R-14 | ✅ konta Blop (Drasl) z kodem zaproszenia, authlib-injector | [ADR-0003](decisions/ADR-0003.md) |
| R-06 | ✅ Modrinth + pliki z serwera; ⏳ CurseForge (brak klucza API, bez terminu) | [curseforge-api](../03-modding/curseforge-api.md) |
| R-12 | ✅ Fabric, NeoForge (MVP), Forge od 1.12.2 (0.5.0) | [mod-loaders](../03-modding/mod-loaders.md) |
| R-17 | ✅ wysyłka logów do blop-hub (po MVP, 2026-12-11) | [ADR-0009](decisions/ADR-0009.md) |
| R-20 | ✅ paczki lokalne (0.6.0), udostępnianie i propozycje (0.7.0); ⏳ import `.mrpack` (0.8.0, w toku) | [ADR-0010](decisions/ADR-0010.md), [ADR-0016](decisions/ADR-0016.md), [ADR-0018](decisions/ADR-0018.md) |
| R-21 | ✅ ogłoszenia (0.1.2) | F-34 |
| R-22 | ✅ `blopctl` (0.2.0; `pack` natywnie w Rust od 0.5.0) | [ADR-0011](decisions/ADR-0011.md) |
| R-23 | ✅ `blopctl game` (0.3.0) | [ADR-0012](decisions/ADR-0012.md) |
| N-01 | ✅ Windows (NSIS) + Linux (AppImage, `.deb`, `install-launcher.sh`) | [ADR-0008](decisions/ADR-0008.md) |
| N-02 | ✅ każdy plik sprawdzany przed zapisem (sha1 dla plików Mojanga/Modrinth, sha256 dla zasobów katalogu Blop) | `blop-core::hash`, [mod-sync](../04-launcher/mod-sync.md) |
| N-03 | ✅ pobieranie do `<plik>.part` i atomowa zmiana nazwy po sprawdzeniu sumy; ponowne uruchomienie pomija pliki już zgodne (wznawianie w obrębie pliku — brak) | `blop-core::download` |
| N-04 | ✅ tokeny w magazynie systemowym (crate `keyring`), awaryjnie plik `0600` z ostrzeżeniem | [ADR-0008](decisions/ADR-0008.md) |
| N-05 | ✅ równoległe pobieranie z limitem prędkości i liczby połączeń; wspólne biblioteki, assety i runtime'y Javy w folderze danych | [app-structure](../08-architecture/app-structure.md) |

## Wpływ na launcher

- Każdy nowy pomysł z pętli Q&A ([discovery](../07-product/features.md)) dostaje ID `F-xx` i link do `R-xx`.
- Nowe wymagania dopisujemy tutaj z datą i źródłem (kto zgłosił).

## Otwarte pytania

- [x] N-01: na jakich systemach grają znajomi? → Windows + Linux, bez macOS (2026-12-11)
- [x] Czy paczki mogą być prywatne? → **nie, wszyscy zalogowani widzą wszystkie** (2026-12-11).
- [x] Wiele kont → po MVP (F-12, [ADR-0005](decisions/ADR-0005.md)); od 2026-12-14 przesunięte na **po 1.0.0** ([ADR-0018](decisions/ADR-0018.md)).
- [ ] R-06 CurseForge — czy w ogóle potrzebne (wymaga klucza API i zgody na ToS)? Dotąd bez terminu (TODO: „gdy potrzebne”).

## Powiązane

- [Wizja](vision.md) — skąd biorą się wymagania.
- [Funkcjonalności](../07-product/features.md) — realizacja wymagań.
- [MVP](../07-product/mvp.md) — które wymagania wchodzą w pierwszą wersję.
