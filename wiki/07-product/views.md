---
id: views
title: Lista widoków
category: product
status: draft
updated: 2026-12-13
depends_on: [requirements]
related: [features, design-system, design-references]
sources: []
---

# Lista widoków

> **TL;DR:** Wszystkie ekrany launchera z celem, zawartością i powiązanymi funkcjami (`F-xx`). Lista wstępna
> wynikająca z wymagań — rozwijana w pętli Q&A (etap 5, `/discovery-loop`).

## Kontekst

Etap 5. Widoki są podstawą makiet (etap 7) i architektury UI (etap 8).

## Szczegóły

### Widoki wstępne (z wymagań)
| ID | Widok | Cel | Wymagania | Status |
|----|-------|-----|-----------|--------|
| V-01 | Pierwsze uruchomienie / onboarding | **ekran powitalny z 2 drogami**: logo + „Mam zaproszenie” (kod/link → rejestracja konta Blop) lub „Mam już konto” (→ V-02); po zalogowaniu od razu V-03 | R-11, R-14 | ustalony 2026-12-11 |
| V-02 | Logowanie / wybór konta | konto Blop (login + hasło) lub „Zaloguj przez Microsoft” (OIDC Drasl) | R-11, R-13 | do ustalenia |
| V-03 | Widok paczki (baner) | pasek boczny z ikonami paczek + duży baner wybranej paczki (tło, nazwa, status serwera, GRAJ) — [design-system](../05-design/design-system.md) | R-04, R-05 | układ ustalony 2026-12-11 |
| V-04 | Szczegóły paczki | **zakładki pod banerem V-03**: Przegląd / Mody / Zmiany / Serwer — bez osobnej strony | R-05, R-07 | ustalony 2026-12-11 |
| V-05 | Instalacja / synchronizacja (postęp) | **postęp w miejscu przycisku GRAJ** (jak makieta v1), szczegóły (pliki, prędkość, błędy) po rozwinięciu; w trakcie można przeglądać inne paczki | R-06, R-07 | ustalony 2026-12-11 |
| V-06 | Ustawienia paczki | **piąta zakładka „Ustawienia” przy banerze** (⚙ przy GRAJ do niej prowadzi); RAM na wierzchu, JVM/Java/mody opcjonalne w „Zaawansowane” | R-08 | ustalony 2026-12-11 |
| V-07 | Ustawienia launchera | język (PL/EN), domyślny RAM i zarządzanie Javą, limit pobierania (prędkość, liczba połączeń), zachowanie okna (tray podczas gry, start z systemem, zamknięcie → minimalizacja); **bez** zmiany folderu danych | R-09, R-18 | ustalony 2026-12-11 |
| V-08 | Aktualizacja launchera | pobieranie **w tle**, dyskretny pasek „Nowa wersja gotowa — Uruchom ponownie” (+ changelog); instalacja najpóźniej przy następnym starcie | R-09 | ustalony 2026-12-11 |
| V-09 | Gra uruchomiona / konsola | launcher **chowa się do zasobnika** (tray) na czas gry, wraca po jej zamknięciu; przy crashu sam się pokazuje z informacją i „Wyślij log” (log + crash report → VPS, gracz dostaje kod zgłoszenia) | — | ustalony 2026-12-11; **MVP (M5)**: minimalizacja zamiast zasobnika, okno awarii z rozpoznaną przyczyną (RAM / mody / Java / grafika), końcówką logu, nazwą crash-reportu i akcją (zmień RAM / napraw / zagraj ponownie); wysyłka logu po MVP |
| V-10 | Dashboard („Start”) | **ekran startowy**, pierwsza ikona paska bocznego: siatka kart wszystkich paczek (status, aktualizacja, serwer), znajomi online, „ostatnio grane”; klik karty → V-03 | R-04 | ustalony 2026-12-11 |
| V-11 | Konto i skin | zmiana skina/peleryny konta Blop (Drasl), podgląd | R-11 | do ustalenia |
| V-12 | Moje paczki (lokalne) | **ikony w pasku bocznym pod paczkami serwera** (oddzielone kreską) + przycisk „+” (nowa: wersja, loader; albo kopia paczki serwera); ten sam baner i zakładki co paczka serwera, zakładka Mody z panelem „+ Dodaj zawartość” (Modrinth: mody, resourcepacki, shadery), przełączniki wyłączania, „Dostępne aktualizacje (N)”; menu: Duplikuj, Zmień nazwę/ikonę, Usuń; kreator: nazwa, loader (Fabric/NeoForge/Forge/vanilla), wersja MC (pełne wydania); „Zaproponuj adminowi”, „Udostępnij znajomemu” w 0.7.0 (2026-12-12, runda 2026-12-13) | R-20 | makieta do zrobienia |

### Pomysły (decyzje 2026-12-11)
- Przyjęte: status serwera gry (F-19), znajomi online (F-21), zmiana skina (F-22), dashboard (F-24).
- Odrzucone (na teraz): newsy od właściciela, galeria screenshotów, kopie zapasowe światów.
- Zmiana 2026-12-12: **ogłoszenia admina przyjęte** (F-34: pasek na Start + przypięte do paczki); dochodzi V-12 Moje paczki (lokalne, [ADR-0010](../01-project/decisions/ADR-0010.md)).

> **Słownictwo:** w UI paczka nazywa się **„serwer”** ([glossary](../01-project/glossary.md)), np. „Ustawienia serwera”.

## Wpływ na launcher

- Każdy widok → komponent/route w aplikacji; nawigacja ustalana w etapie 8.

## Otwarte pytania

- [x] Nawigacja → **wąski pasek boczny z ikonami** (2026-12-11).
- [x] Które pomysły wchodzą do zakresu? → znajomi online, zmiana skina, dashboard (2026-12-11).
- [x] V-10 Dashboard → ekran startowy z kartami paczek, znajomymi online i „ostatnio grane” (2026-12-11).

### Mapa nawigacji
```
V-01 Powitanie ─┬─ Mam zaproszenie → rejestracja ─┐
                └─ Mam konto → V-02 Logowanie ───┴→ V-10 Start (dashboard)
Pasek boczny: [Start V-10] [ikony paczek → V-03 baner + zakładki Przegląd|Mody|Zmiany|Serwer|Ustawienia] … [⚙ V-07] [awatar → V-11]
GRAJ → V-05 (postęp w miejscu przycisku) → gra → V-09 (tray / crash)
V-08 aktualizacja launchera — powiadomienie globalne
```

## Powiązane

- [Wymagania](../01-project/requirements.md) — źródło widoków.
- [Funkcjonalności](features.md) — co dzieje się w każdym widoku.
- [Design system](../05-design/design-system.md), [Referencje](../05-design/design-references.md) — wygląd.
