---
id: features
title: Lista funkcjonalności
category: product
status: verified
updated: 2026-12-23
depends_on: [requirements, views]
related: [mvp, launcher-references, ADR-0003, ADR-0005, ADR-0010]
sources: [https://github.com/Kassek-dev/blop-launcher/releases]
---

# Lista funkcjonalności

> **TL;DR:** Katalog funkcji `F-xx` z priorytetem (MoSCoW), widokiem i wymaganiem, które realizuje.
> Wypełniany w pętli Q&A (etap 5); selekcja do MVP w [mvp](mvp.md). Kolumna „Wydanie” pokazuje, w której wersji funkcja
> trafiła do graczy (stan: najnowsze wydanie **0.7.0**, 2026-12-14).

## Kontekst

Etap 5. Każda funkcja musi być powiązana z wymaganiem `R-xx` i widokiem `V-xx`.

## Szczegóły

### Funkcje wstępne (z wymagań)
| ID | Funkcja | Priorytet | Widok | Wymaganie | Wydanie |
|----|---------|-----------|-------|-----------|-----|
| F-01 | ~~Logowanie Microsoft (pełny łańcuch MC)~~ — zastąpione przez F-13/F-15 ([ADR-0003](../01-project/decisions/ADR-0003.md)) | Won't (teraz) | V-02 | R-02 | — |
| F-02 | ~~Konto offline (sam nick)~~ — zastąpione przez F-13 | Won't (teraz) | V-02 | R-03 | — |
| F-03 | Pobieranie katalogu paczek z VPS | Must | V-03 | R-05 | ✅ MVP |
| F-04 | Instalacja paczki (MC + loader + Java + mody) | Must | V-05 | R-04, R-06 | ✅ MVP |
| F-05 | Synchronizacja/aktualizacja paczki z manifestem | Must | V-05 | R-07 | ✅ MVP |
| F-06 | Ustawienia RAM i JVM per paczka | Must | V-06 | R-08 | ✅ MVP |
| F-07 | Uruchomienie gry | Must | V-03 | R-04 | ✅ MVP |
| F-08 | Samoaktualizacja launchera — w tle, instalacja przy restarcie | Must | V-08 | R-09 | ✅ MVP (samoaktualizacja sprawdzona 0.1.0 → 0.1.1 na Windows i AppImage) |
| F-09 | Weryfikacja / naprawa instancji | Should | V-06 | R-07 | ✅ MVP (M3: „Napraw pliki” = pełna weryfikacja sum) |
| F-10 | Mody opcjonalne (tylko klienckie, oznaczone w manifeście) — przełączniki w zakładce Ustawienia paczki | Should | V-06 | R-08 | ✅ MVP |
| F-11 | Auto-połączenie z serwerem gry | Could | V-03 | — | ✅ MVP (M3/M5: Quick Play z manifestu, przełącznik w Ustawieniach serwera) |
| F-12 | Wiele kont i przełączanie | Could | V-02 | R-02, R-03 | po 1.0.0 |
| F-13 | Logowanie kontem Blop (Drasl, Yggdrasil) + authlib-injector | Must | V-02 | R-11 | ✅ MVP |
| F-14 | Rejestracja konta Blop z kodem zaproszenia | Must | V-01, V-02 | R-14 | ✅ MVP |
| F-15 | Połączenie konta Blop z Microsoft / logowanie przez Microsoft (OIDC Drasl) | Should | V-02, V-07 | R-13 | po 1.0.0 |
| F-16 | Import nicku/UUID premium przy rejestracji (wyzwanie skina) | Could | V-01 | R-13 | po 1.0.0 |
| F-17 | Changelog paczki przy automatycznej aktualizacji | Must | V-05 | R-15 | ✅ MVP |
| F-18 | Kod/link zaproszenia w launcherze (`blop://invite/<kod>`) → rejestracja konta Blop bez wychodzenia z aplikacji | Must | V-01, V-02 | R-14 | ✅ MVP |
| F-19 | Status serwera gry na banerze paczki (online/offline, liczba graczy) | Should | V-03 | — | ✅ MVP |
| F-20 | Automatyczne usuwanie plików spoza manifestu z `mods/` | Must | V-05 | R-07, R-16 | ✅ MVP (tylko paczki serwera) |
| F-21 | Znajomi online — kto gra i w której paczce; dodawanie znajomych po nicku, „Teraz online” | Could | V-10 | — | ✅ 0.1.0 (blop-hub, [ADR-0009](../01-project/decisions/ADR-0009.md)) |
| F-22 | Zmiana skina/peleryny konta Blop z launchera (Drasl) + podgląd | Could | V-11 | R-11 | ✅ 0.1.0: skin + model + podgląd + awatary; ✅ 0.5.0: peleryny ([ADR-0014](../01-project/decisions/ADR-0014.md)): własny PNG 64×32 lub galeria admina (`blopctl cape`), hasło przy każdej zmianie; galeria skinów (`blopctl skin`, bez hasła); gotowe 6 skinów + 6 peleryn w `server/gallery/` |
| F-23 | Chowanie do zasobnika podczas gry; okno crasha z „Wyślij log” | Should | V-09 | — | ✅ 0.1.0: zasobnik i okno awarii; „Wyślij log” → F-26 |
| F-27 | Interfejs PL + EN (i18n od początku), domyślnie polski | Must | wszystkie | R-18 | ✅ MVP |
| F-28 | Ustawienia launchera: domyślny RAM, zarządzanie Javą, limit pobierania, zachowanie okna | Should | V-07 | R-08 | ✅ MVP; „start z systemem” odrzucony (2026-12-14) |
| F-26 | Wysyłka logów/crash reportów na VPS (endpoint), kod zgłoszenia dla gracza | Should | V-09 | R-17 | ✅ 0.1.0 (blop-hub; admin: `blopctl reports` / `report <kod>`, lokalnie `dev.sh reports`) |
| F-24 | Dashboard „Start” — ekran startowy z kartami paczek, „ostatnio grane” | Should | V-10 | R-04 | ✅ MVP (od 0.6.0 także „Twoje paczki”) |
| F-25 | Zakładki paczki: Przegląd / Mody / Zmiany / Serwer / Ustawienia | Should | V-04, V-06 | R-05, R-07, R-08 | ✅ MVP: Przegląd, Zmiany, Ustawienia; 0.1.0: Mody; zakładka „Serwer” — **odrzucona** (2026-12-14), dane serwera w Przeglądzie |
| F-29 | „Otwórz folder paczki” — otwiera `instances/<pack-id>/.minecraft` w menedżerze plików (zrzuty, światy, własne resourcepacki) | Should | V-04 | R-08 | ✅ MVP |
| F-30 | Lokalna paczka gracza: wersja MC + loader (Fabric / NeoForge / Forge albo **vanilla bez loadera**) + mody, **resourcepacki i shadery** z Modrinth (wyszukiwarka, wersje i zależności automatycznie, aktualizacje); gra w singlu i na **dowolnym serwerze** (adres wpisany przez gracza, Quick Play) | Should | V-12 | R-20 | ✅ 0.6.0 ([ADR-0010](../01-project/decisions/ADR-0010.md), [ADR-0015](../01-project/decisions/ADR-0015.md)) |
| F-31 | „Zaproponuj adminowi” — **przez hub**: gracz wysyła propozycję z komentarzem (opis paczki + configi jak w F-37); na serwerze `blopctl pack proposals` listuje, `blopctl pack import <nr> <nazwa>` tworzy źródło paczki (`pack.toml` + configi) do zwykłego `pack release` (pętla 2026-12-14) | Could | V-12 | R-20 | ✅ 0.7.0 ([ADR-0017](../01-project/decisions/ADR-0017.md)) |
| F-32 | Gra w lokalnej paczce widoczna u znajomych („Teraz online”) | Could | V-10 | R-20 | ✅ 0.6.0 |
| F-33 | Kopia lokalna paczki serwera — **niezależna**: zamraża stan z chwili utworzenia, dalej zwykła paczka lokalna (2026-12-12) | Should | V-04, V-12 | R-20 | ✅ 0.6.0 |
| F-34 | Ogłoszenia admina: globalne na Start i przypięte do paczki, poziom info/ważne, data wygaśnięcia, zamykane przez gracza; w podpisanym katalogu (dawniej pack-builder, od 0.5.0 `blopctl announce`); `blopctl pack release` dodaje auto-ogłoszenie nowej wersji (wyłączane flagą) | Should | V-10, V-03 | R-21 | ✅ 0.1.2 (2026-12-12) |
| F-35 | „Dołącz do znajomego” — przycisk przy grającym znajomym (Start „Teraz online”, Znajomi) gdy jest na serwerze paczki, i zaproszenie „Graj ze mną” (z menu w zasobniku, ważne dopóki zapraszający gra; pasek + powiadomienie systemowe): instalacja paczki (pytanie z rozmiarem) i gra od razu połączona z serwerem paczki; tylko znajomi ([ADR-0013](../01-project/decisions/ADR-0013.md)); od 0.7.0 także z paczki lokalnej z adresem serwera — odbiorca dołącza własną paczką z tymi samymi modami ([ADR-0016](../01-project/decisions/ADR-0016.md) pkt 10) | Could | V-10 | — | ✅ 0.4.0 (paczki serwera), 0.7.0 (paczki lokalne); 🧑 test na dwóch kontach |
| F-36 | Powiadomienia (systemowe, gdy okno schowane + plakietka): zaproszenie do znajomych / przyjęte zaproszenie, ważne ogłoszenie, nowa wersja zainstalowanej paczki — ✅ 0.4.1: każda rzecz raz na uruchomienie, stare (sprzed startu launchera) bez powiadomienia; zaproszenia do gry od 0.4.0 | Could | — | R-21 | ✅ 0.4.1 (udostępnione paczki: 0.7.0) |
| F-38 | Serwer gry na paczkę (`blopctl game`): mody z paczki, aktualizacja przy wydaniu (od razu / odliczanie 5 min + ogłoszenie w launcherze), kopie świata, konsola/`say`/`op`, whitelista, ustawienia, statystyki, pre-generacja | Must | V-03 | R-23 | ✅ 0.3.0 |
| F-40 | Zmiana folderu danych (Ustawienia → Gra): jeden folder na Javę, pliki gry i instancje; przeniesienie z paskiem postępu przy zamkniętej grze, tylko do pustego folderu lub istniejącego folderu Blop; „Przywróć domyślny” | Should | V-07 | — | ✅ 0.3.0 (🧑 test ręczny na innym dysku pod Windows) |
| F-41 | Ikony paczek: domyślna ikona generowana w launcherze z id paczki — pikselowy **przedmiot** 16×16 w stylu MC (miecz, kilof, siekierka, łuk, pochodnia, mikstura, klejnot, jabłko, kwiatek, klucz, księga, tarcza — w jednym z 8 kolorów materiału, na kaflu podbarwionym tym kolorem; po najechaniu przedmiot podskakuje i przechyla się, z błyskiem po kształcie, wyłączone przy „ogranicz ruch”; ten sam wzór zawsze dla tej samej paczki, bez grafik Mojanga; używana też dla paczek lokalnych od 0.6.0); własna ikona i baner przez `blopctl pack icon|banner <paczka> <plik>` (sprawdza format/rozmiar, kopiuje do źródła paczki, przypomina o `pack release`) — kod: `app/src/lib/design/packIcon.ts`, `blopctl/src/packimg.rs`; stara zastępcza ikona z `pack init` (szmaragdowy kwadrat) rozpoznawana po sha256 i pomijana (launcher + `pack release`), `init` już jej nie tworzy | Should | V-03, V-10 | — | ✅ 0.5.0 |
| F-39 | ~~Mapa świata w przeglądarce (BlueMap, `map.<domena>`, tylko zalogowani kontem Blop); w launcherze przycisk „Mapa”~~ — **odrzucone** 2026-12-12 (zbędny dodatek; BlueMap można dodać do paczki samemu jako mod `--server-only`) | — | V-03 | R-23 | — |
| F-37 | Udostępnij lokalną paczkę znajomemu **przez hub**: idzie opis (wersja MC, loader, lista projektów Modrinth z wersjami) **+ spakowany folder `config`** (z limitem rozmiaru); pliki spoza Modrinth (własne jary z kopii paczki serwera) pomijane z ostrzeżeniem; u znajomego powiadomienie i „Dodaj” → taka sama paczka lokalna, pliki pobierane z Modrinth. „Dołącz” bez pasującej paczki **zostaje nieaktywne** (najpierw udostępnienie) — pętla 2026-12-14 | Could | V-12, V-10 | R-20 | ✅ 0.7.0 ([ADR-0016](../01-project/decisions/ADR-0016.md)) |
| F-45 | Przyjęcie udostępnionej paczki (F-37): powiadomienie systemowe + wpis w Znajomych z **Dodaj / Odrzuć**, ważne 7 dni; przed dodaniem **podgląd** (lista modów z ikonami Modrinth, rozmiar); kopia **niezależna** — ponowne udostępnienie proponuje aktualizację istniejącej kopii | Could | V-10, V-12 | R-20 | ✅ 0.7.0 |
| F-46 | Pochodzenie paczki lokalnej w Przeglądzie: „Od Kuby · 14 grudnia” (jak „Kopia „Survival 2027”” przy F-33) | Could | V-12 | R-20 | ✅ 0.7.0 |
| F-47 | Import paczki `.mrpack` (format Modrinth): w kreatorze „Nowa paczka” **z pliku** albo **modpack z Modrinth** (wyszukiwarka); bierze tylko pliki z Modrinth, resztę (jary z GitHuba/GitLaba, jary w `overrides/mods`) **pomija z ostrzeżeniem**; po imporcie **niezależna paczka lokalna** (bez śledzenia wersji modpacka); w `blopctl` jako źródło paczki serwera | Should | V-12 | R-20 | 0.8.0 ✅ ([ADR-0018](../01-project/decisions/ADR-0018.md)) |
| F-48 | Panel www admina `admin.<domena>` (`blopctl panel`, logowanie kontem admina Blop, komputer i telefon + PWA, styl launchera, po polsku): gracze i zaproszenia, paczki (zawartość, configi z edytorem, aktualizacje modów, wydanie przez podgląd, import modpacka, propozycje), ogłoszenia i galeria, serwer i serwery gry z pełną konsolą, pulpit z wykresami, „Do przejrzenia”, dziennik działań — pełne zmiany; instalacja, aktualizacja, przywracanie kopii i konfiguracja zostają w `blopctl` | Should | — | R-24 | ✅ 0.9.0 ([ADR-0019](../01-project/decisions/ADR-0019.md), [ADR-0020](../01-project/decisions/ADR-0020.md)); 0.9.1: kafelki paczek + strona paczki z górnymi zakładkami, przeglądarka Modrinth (typy, kategorie, sortowanie), wersje MC z listy z loaderami wg wersji, główki graczy, usuwanie paczki (archiwum, `blopctl pack delete`) (uwagi właściciela 2026-12-14) |
| F-49 | Wbudowana animowana ikona paczki serwera do wyboru (przedmiot × kolor, jak F-41/F-44): `pack.toml` `icon_item` → katalog `iconItem` → launcher; w panelu i `blopctl pack icon --item`; własny PNG ma pierwszeństwo | Should | V-03 | R-24 | 0.9.1 (właściciel 2026-12-14: „nowe pole w katalogu”); 1.0.0: + `gear`, `crown`, `mushroom` (15 przedmiotów) |
| F-50 | Czas gry per paczka (serwerowa i własna): łącznie, ostatnie 7 dni, ostatnie 5 sesji w Przeglądzie, suma w banerze; tylko lokalnie (`playtime.json` obok `.minecraft`), sesje od 60 s | Could | V-03, V-12 | R-04 | 1.0.0 (właściciel 2026-12-15) |
| F-51 | Opis nowej wersji launchera w launcherze („Co nowego” na pasku aktualizacji i w Ustawieniach), z `docs/release-notes/<wersja>.md` | Should | V-08 | R-09 | 1.0.0 (właściciel 2026-12-15) |
| F-52 | Własne menu pod prawym przyciskiem zamiast menu silnika przeglądarki: paczka (Graj, folder, naprawa, ustawienia; własna też: udostępnij, duplikuj, nazwa i ikona, usuń), pole tekstowe (wytnij/kopiuj/wklej/zaznacz), zaznaczony tekst (kopiuj), tło (odśwież, nawigacja) | Should | wszystkie | — | 1.0.1 (właściciel 2026-12-15) |
| F-53 | Usunięcie zainstalowanej paczki serwera z komputera: Ustawienia paczki i menu pod prawym przyciskiem; domyślnie zostają światy, zrzuty i czas gry (następna instalacja je przejmuje), wspólne pliki zawsze | Should | V-06 | R-07 | 1.0.1 (właściciel 2026-12-15) |
| F-54 | Główny przycisk paczki serwera: **Zainstaluj** / **Zaktualizuj** (same pliki, gra nie startuje) / **Graj**; offline „Graj” w zainstalowaną wersję. „Dołącz” do znajomego nadal instaluje i uruchamia za jednym razem | Should | V-03, V-10 | R-15 | 1.0.1 (właściciel 2026-12-15) |
| F-55 | Wybór wersji moda przy dodawaniu i zmiana wersji moda w paczce: panel (paczki serwera) i launcher (własne paczki); wybrana wersja jest przypięta, „Najnowsza” znów śledzi aktualizacje | Should | V-12, panel | R-07 | 1.0.2 (właściciel 2026-12-15) |
| F-56 | Adres serwera gry i auto-łączenie jako formularz w panelu; wydanie z przykładowym adresem (`*.example.com`) jest blokowane | Should | panel | R-07 | 1.0.2 (2026-12-15) |
| F-57 | Dodawanie zawartości do własnej paczki jak w panelu www: zakładka na całą szerokość, filtry po lewej (wszystkie kategorie Modrinth), karty, okno moda z wyborem wersji; zastępuje wąski panel boczny | Should | V-12 | R-07 | 1.0.2 (właściciel 2026-12-15) |
| F-58 | Mody bez stabilnego wydania: „Najnowsza” = beta, potem alfa, z ostrzeżeniem w panelu; bez terminala, także dla zależności i przy wydaniu | Should | panel | R-07 | 1.0.3 (właściciel 2026-12-16) |
| F-59 | Zmiana hasła konta Blop w launcherze (obecne + nowe hasło); ten komputer zostaje zalogowany, pozostałe nie | Should | V-11 | R-11 | 1.0.3 (właściciel 2026-12-16) |
| F-60 | Zmiana ustawień moda w paczce: gracze i serwer gry / tylko gracze / tylko serwer / wg Modrinth, opcjonalny, domyślnie wyłączony („Zmień…” w panelu, `pack set`) | Should | panel | R-07 | 1.0.4 (właściciel 2026-12-16) |
| F-61 | Mody z pliku w paczkach serwera: „Wgraj plik…” / przeciągnięcie w panelu, `blopctl pack add-file`; nazwa, wersja, loader i strona z pliku; „Podmień plik…” zachowuje ustawienia; import `.mrpack` bierze też pliki z GitHuba/GitLaba i jary z overrides. Jedyne zewnętrzne źródło modów: Modrinth | Should | panel | R-06 | 1.0.5 ([ADR-0021](../01-project/decisions/ADR-0021.md), właściciel 2026-12-23) |
| F-62 | Podgląd skina 3D w Koncie: postać 3D z obrotem myszką i animacją do wyboru (stoi / chodzi / biegnie / pauza; przy „ogranicz ruch” bez animacji), peleryna albo elytra; też dla skina z galerii i pliku przed zapisaniem; ten sam podgląd w panelu przy galerii skinów i peleryn (wzór: Modrinth App, NameMC; biblioteka skinview3d) | Should | V-11 | R-11 | 1.0.5 (właściciel 2026-12-23) |
| F-63 | Globalny RAM (Ustawienia launchera) jest domyślny także dla paczek serwera bez własnego ustawienia; minimum paczki obowiązuje, zalecany RAM admina jako podpowiedź (dotąd błąd: brany zalecany z manifestu); w ustawieniach paczki suwak z oznaczeniami „zalecane przez admina” i „globalne” oraz przycisk „Jak globalne” | Must | V-06, V-07 | R-08 | 1.0.5 (właściciel 2026-12-23) |
| F-64 | Propozycja paczki w panelu: lista pozycji jak w Zawartości (ikony, wersja, typ, rozmiar, „wymagany przez”, link do Modrinth), informacje ogólne (loader, MC, serwer, rozmiar, liczby wg typu, pominięte, data), pliki configów z podglądem, sprawdzenie zgodności z Modrinth przed utworzeniem (problemy jako ostrzeżenie, utworzenie dalej możliwe, problematyczne pozycje pominięte i wypisane), różnice względem paczki serwera, gdy propozycja jest jej kopią | Should | panel | R-20 | 1.0.5 (właściciel 2026-12-23) |
| F-65 | Wyszukiwarka modpacków z Modrinth jak przeglądarka modów: filtry (wersja MC, loader, kategorie), sortowanie, karty, „Pokaż więcej” do końca wyników; po kliknięciu karta modpacka (opis, galeria, autor, pobrania, wybór wersji, ile plików i ile zostanie pominiętych, nazwa, „Utwórz”); w kreatorze launchera i w panelu („Nowa paczka → Z modpacka” zamiast pola na slug) | Should | V-12, panel | R-20 | 1.0.5 (właściciel 2026-12-23) |
| F-66 | Zmiana nicku: gracz w launcherze (Konto, z hasłem, raz na 30 dni), admin w panelu i `blopctl user rename` (bez limitu); zmiana przez serwer Blop; logowanie nowym nickiem (login w Draslu zostaje ukryty); stary nick zarezerwowany 30 dni; „dawniej: …” u znajomych przez 14 dni; historia nicków w panelu | Should | V-11, panel | R-11 | 1.0.5 ([ADR-0022](../01-project/decisions/ADR-0022.md), właściciel 2026-12-23) |
| F-42 | Duplikuj lokalną paczkę (kopia z modami i configami; światy opcjonalnie, jak F-33) — punkt wyjścia dla innej konfiguracji, skoro wersji MC nie da się zmienić | Should | V-12 | R-20 | ✅ 0.6.0 |
| F-43 | Wyłącz mod / resourcepack bez usuwania (przełącznik przy pozycji w zakładce Mody paczki lokalnej) | Should | V-12 | R-20 | ✅ 0.6.0 |
| F-44 | Nazwa i ikona lokalnej paczki do zmiany w każdej chwili: generowana ikona-przedmiot (F-41) albo własny obrazek | Should | V-12 | R-20 | ✅ 0.6.0 |

„MVP” = zakres [ADR-0005](../01-project/decisions/ADR-0005.md) (2026-12-11), wydany jako 0.1.0 (2026-12-12). „✅ 0.1.0” = funkcje
spoza MVP zrobione 2026-12-11 i wydane razem z 0.1.0. Daty wydań: [GitHub Releases](https://github.com/Kassek-dev/blop-launcher/releases).

### Runda 2026-12-12 (po wydaniu 0.1.x)
- Przyjęte: F-30…F-37 (lokalne paczki — [ADR-0010](../01-project/decisions/ADR-0010.md), ogłoszenia z auto-ogłoszeniem wydania, dołącz do znajomego, powiadomienia, udostępnianie paczki znajomemu).
- Szczegóły: lokalne paczki w pasku bocznym pod serwerami (+ „+”); kopia paczki serwera niezależna; powiadomienia: zaproszenia, ważne ogłoszenia, nowa wersja paczki (bez „znajomy zaczął grać”).
- Serwer gry (pętla 2026-12-12, [ADR-0012](../01-project/decisions/ADR-0012.md)): F-38 w 0.3.0; F-39 mapa odrzucona (2026-12-12).
- F-41 (2026-12-13, właściciel): wariant A — generowany blok MC zamiast kafelka z literą; odrzucone: mozaika ikon modów, logo loadera, sam ładniejszy kafelek. Tego samego dnia zmiana: zamiast bloków **przedmioty** + minimalna animacja po najechaniu (bloki się nie spodobały).
- F-35 (pętla 2026-12-12, [ADR-0013](../01-project/decisions/ADR-0013.md)): serwer paczki, „Dołącz” tylko gdy znajomy jest na serwerze, zaproszenie „Graj ze mną” z zasobnika (bez informacji zwrotnej), tylko znajomi, pytanie z rozmiarem przy braku paczki, powiadomienia systemowe o zaproszeniu (część F-36).
- Na teraz nie (stan 2026-12-12): import .mrpack/zip (→ `.mrpack` w 0.8.0, F-47), czysta vanilla jako osobna funkcja (→ vanilla jako opcja kreatora paczki lokalnej, 0.6.0), Discord Rich Presence, galeria zrzutów ekranu, powiadomienie „znajomy zaczął grać”, ostrzeżenia zgodności modów jako osobna funkcja.

### Pomysły na później (właściciel 2026-12-15: nie w 1.0.0, do rozważenia)
- **Cofnięcie wydania paczki**: w panelu / `blopctl` „Przywróć wersję” — gracze wracają do poprzedniej, działającej (dziś: ręczne wydanie starej zawartości).
- **Kopie światów jednoosobowych**: automatycznie przed aktualizacją paczki, przywracanie z launchera.
- **Galeria zrzutów ekranu**: ze wszystkich paczek; podgląd, kopiowanie, otwarcie folderu (odłożone też 2026-12-12).
- **Powiadomienia na Discord**: nowa wersja paczki, ogłoszenie, awaria serwera gry (webhook po stronie serwera).

## Wpływ na launcher

- Funkcje Must → kandydaci do [MVP](mvp.md) (MVP domknięte w 0.1.x).
- Nowe funkcje dostają kolejne ID (`F-67`…); ID nie są przenumerowywane, także po odrzuceniu (F-01, F-02, F-39).
- Kolejne wersje: 0.8.0 wg [ADR-0018](../01-project/decisions/ADR-0018.md); przed 1.0.0 F-48; 1.0.0: F-50, F-51; po 1.0.0 F-12, F-15, F-16.

## Otwarte pytania

- [x] Runda 2026-12-23 (F-62…F-65): skin 3D → obrót + animacja do wyboru + peleryna/elytra, też w panelu (bez przybliżania i bez 3D przy kafelkach galerii); RAM → globalny wygrywa, suwak z oznaczeniami; propozycja → pełna lista, informacje, configi, zgodność jako ostrzeżenie, różnice z paczką serwera; modpacki → jak przeglądarka modów + karta modpacka. Odrzucone: zapamiętane wyszukiwanie modpacków.

- [x] Runda widoków (2026-12-11): F-21…F-28.
- [x] Podział na MVP — [mvp](mvp.md), [ADR-0005](../01-project/decisions/ADR-0005.md) (2026-12-11).
- [x] Lokalne paczki — zakres 0.6.0 → **F-30 + F-33 + F-32**; F-31 i F-37 w 0.7.0 (2026-12-13).
- [x] Loadery lokalnej paczki → **Fabric, NeoForge, Forge + vanilla** (2026-12-13).
- [x] Zawartość poza modami → **resourcepacki i shadery z Modrinth**; bez własnych `.jar` i bez importu `.mrpack` (2026-12-13).
- [x] Gdzie grać → **singiel + dowolny serwer** (adres wpisany przez gracza) (2026-12-13).
- [x] Aktualizacje modów w paczce lokalnej → **ręcznie z podpowiedzią** „Dostępne aktualizacje (N)”, pojedynczo lub wszystkie (2026-12-13).
- [x] Kopia paczki serwera (F-33) → **mody, configi, `options.txt`, resourcepacki, shadery; światy opcjonalnie** (checkbox, domyślnie wyłączony) (2026-12-13).
- [x] Zmiana wersji MC / loadera w paczce lokalnej → **nie**: ustalone przy tworzeniu; inna wersja = nowa paczka (2026-12-13).
- [x] Wersje MC w kreatorze → **tylko pełne wydania** (bez snapshotów) (2026-12-13).
- [x] Przeglądarka Modrinth → **wysuwany panel „+ Dodaj zawartość” w zakładce Mody** (wyszukiwarka, filtr typu, kategorie, popularność; zależności automatycznie) (2026-12-13).
- [x] Co widzą znajomi (F-32) → **nazwa paczki z dopiskiem „własna”**; „Dołącz” tylko, gdy paczka ma adres serwera (2026-12-13).
- [x] Propozycje → przyjęte wszystkie: F-42 Duplikuj, F-43 Wyłącz mod, F-44 Nazwa i ikona (2026-12-13).
- [x] Podgląd moda → **karta szczegółów w panelu „Dodaj zawartość”** (ikona, autor, kategorie, galeria, wersja, strona klient/serwer, zależności, krótki opis) z przyciskiem „Modrinth ↗” do pełnej strony; otwierana z wyniku wyszukiwania i z nazwy moda na liście zainstalowanych; na listach **ikony projektów z Modrinth** (`icon_url`) zamiast liter (2026-12-13).
- [x] Usuwanie paczki lokalnej → **usuwa cały folder po potwierdzeniu** (liczba światów, rozmiar); wspólne pliki zostają (2026-12-13).
- [x] 0.7.0, F-37 transport → **przez hub** (opis paczki, pliki z Modrinth), bez eksportu do pliku (2026-12-14).
- [x] 0.7.0, F-37 zawartość spoza Modrinth → **configi tak** (spakowany `config/`, limit), **własne jary nie** (pomijane z ostrzeżeniem) (2026-12-14).
- [x] 0.7.0, „Dołącz” bez pasującej paczki lokalnej → **zostaje nieaktywne**, najpierw udostępnienie (2026-12-14).
- [x] 0.7.0, zakres → **F-37 + F-31** („Zaproponuj adminowi”); poza 0.7.0: „Zagraj ze mną” z paczki lokalnej, import `.mrpack`/jarów, kopia na nowszą wersję MC (2026-12-14).
- [x] F-31 dostarczenie → **przez hub + `blopctl pack proposals|import`** (2026-12-14).
- [x] F-37 zmiany po udostępnieniu → **kopia niezależna**; ponowne udostępnienie = propozycja aktualizacji kopii u znajomego (2026-12-14).
- [x] F-37 przyjęcie → **powiadomienie + Dodaj/Odrzuć**, ważne 7 dni (F-45) (2026-12-14).
- [x] F-37/F-31 szczegóły → wyłączone mody pomijane, tylko `config/` (limit 5 MB, bez `options.txt`), kilku znajomych naraz — [ADR-0016](../01-project/decisions/ADR-0016.md) (2026-12-14).
- [x] Propozycje → przyjęte: podgląd przed dodaniem (F-45), pochodzenie paczki (F-46); odrzucone: status udostępnienia u wysyłającego (2026-12-14).
- [x] Makieta v4, pytania → aktualizacja kopii zostawia dodatki odbiorcy, configi od nadawcy (stare do kopii zapasowej); propozycja dla admina bez informacji zwrotnej (2026-12-14).
- [x] Plan po 0.7.0 (właściciel, 2026-12-14): **0.8.0** = import `.mrpack` w launcherze i przy tworzeniu paczki serwera (F-47),
  usprawnienia `blopctl` (do ustalenia), eksport logo + fonty z licencją, weryfikacja stron `draft` wiki, strona o tokenach;
  **przed 1.0.0**: panel www (F-48); **po 1.0.0**: F-12, F-15, F-16; **odrzucone**: własne pliki `.jar` w paczce lokalnej,
  kopia paczki na nowszą wersję MC (problemy ze zgodnością), status udostępnienia u wysyłającego, kontrast WCAG AA
  (aplikacja tylko dla właściciela i znajomych).
- [x] 0.8.0, F-47 źródło → **plik `.mrpack` i modpack z Modrinth** (wyszukiwarka w kreatorze) (2026-12-14).
- [x] 0.8.0, F-47 pliki spoza Modrinth → **pomijane z ostrzeżeniem** (2026-12-14).
- [x] 0.8.0, F-47 nowa wersja modpacka → **niezależna kopia**, bez śledzenia (2026-12-14).
- [x] 0.8.0, `blopctl` → **podgląd propozycji** (`pack proposal <nr>`), **podgląd przed wydaniem** (co się zmieni, bez
  publikacji), **więcej w `status`** (gracze online, propozycje, udostępnienia, miejsce huba); odrzucone: `pack unpin` (2026-12-14).
- [x] 0.8.0, F-47 `overrides/` → **wszystko poza jarami** (configi, `options.txt`, resourcepacki w zipach, skrypty) (2026-12-14).
- [x] 0.8.0, `.mrpack` w `blopctl` → **plik i modpack z Modrinth** (`pack import-mrpack`) (2026-12-14).
- [x] 0.8.0, logo i licencje → **pliki logo w repo, logo z napisem, grafika GitHuba, licencje w „O programie”** (2026-12-14).
- [x] 0.8.0, wiki → **weryfikacja wszystkich stron `draft`** równolegle (2026-12-14). Zakres 0.8.0: [ADR-0018](../01-project/decisions/ADR-0018.md).
- [x] F-28 / V-07: „start z systemem” był w ustaleniach widoku V-07, ale nie ma go w kodzie 0.7.0 — zostaje w planie czy odpada? → **odpada** (właściciel, 2026-12-14).
- [x] F-25: zakładka „Serwer” nie powstała (dane serwera w Przeglądzie) — uznać za zamknięte? → **zamknięte**: adres, stan i liczba graczy są w Przeglądzie, osobna zakładka niepotrzebna (właściciel, 2026-12-14)

## Powiązane

- [Wymagania](../01-project/requirements.md), [Widoki](views.md) — powiązania funkcji.
- [MVP](mvp.md) — wybór funkcji do pierwszej wersji.
- [Launchery — referencje](../04-launcher/launcher-references.md) — inspiracje.
- [ADR-0003](../01-project/decisions/ADR-0003.md) — model kont (zmiana F-01/F-02).
- [ADR-0005](../01-project/decisions/ADR-0005.md) — zakres MVP (kolumna „Wydanie”).
- [ADR-0010](../01-project/decisions/ADR-0010.md) — paczki lokalne (F-30…F-33, F-37, F-42…F-44); dalej [ADR-0016](../01-project/decisions/ADR-0016.md) (0.7.0) i [ADR-0018](../01-project/decisions/ADR-0018.md) (0.8.0).
