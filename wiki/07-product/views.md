---
id: views
title: Lista widoków
category: product
status: verified
updated: 2026-12-14
depends_on: [requirements]
related: [features, design-system, design-references]
sources: [https://github.com/Kassek-dev/blop-launcher/releases, https://v2.tauri.app/learn/window-customization/]
---

# Lista widoków

> **TL;DR:** Wszystkie ekrany launchera z celem, zawartością i powiązanymi funkcjami (`F-xx`). Ustalone w pętli Q&A
> (etap 5), zaprojektowane w makietach v1–v4 i zaimplementowane w `app/src/lib/views/`; stan: wydanie **0.7.0** (2026-12-14).

## Kontekst

Etap 5. Widoki są podstawą makiet (etap 7) i architektury UI (etap 8).

## Szczegóły

### Widoki
| ID | Widok | Cel i zawartość | Wymagania | Status (0.7.0) |
|----|-------|-----------------|-----------|----------------|
| V-01 | Pierwsze uruchomienie / onboarding | **ekran powitalny z 2 drogami**: logo + „Mam zaproszenie” (kod/link → rejestracja konta Blop) lub „Mam już konto” (→ V-02); przełącznik języka, wersja; po zalogowaniu od razu V-10 | R-11, R-14 | ✅ MVP (`Welcome`, `Register`) |
| V-02 | Logowanie | konto Blop (login + hasło, Drasl); „Zaloguj przez Microsoft” (OIDC Drasl) widoczne jako nieaktywne — po 1.0.0 (F-15) | R-11, R-13 | ✅ MVP (`Login`); Microsoft po 1.0.0 |
| V-03 | Widok paczki (baner) | pasek boczny z ikonami paczek + duży baner wybranej paczki (tło, nazwa, status serwera F-19, GRAJ); pod banerem ogłoszenia przypięte do paczki (F-34) — [design-system](../05-design/design-system.md) | R-04, R-05 | ✅ MVP (`Server`, `ServerBanner`) |
| V-04 | Szczegóły paczki | **zakładki pod banerem V-03**: Przegląd / Mody / Zmiany (+ Ustawienia = V-06) — bez osobnej strony; zakładki „Serwer” nie ma, dane serwera są w Przeglądzie | R-05, R-07 | ✅ MVP (Mody od 0.1.0) |
| V-05 | Instalacja / synchronizacja (postęp) | **postęp w miejscu przycisku GRAJ**, szczegóły (kroki, pliki, prędkość, błędy) w zakładce; w trakcie można przeglądać inne paczki | R-06, R-07 | ✅ MVP (`InstallSteps`) |
| V-06 | Ustawienia paczki | **zakładka „Ustawienia” przy banerze** (⚙ przy GRAJ do niej prowadzi); RAM na wierzchu, JVM/Java/mody opcjonalne/auto-połączenie w „Zaawansowane”; ten sam układ w paczce lokalnej (+ adres serwera) | R-08 | ✅ MVP |
| V-07 | Ustawienia launchera | język (PL/EN), po uruchomieniu gry (zminimalizuj / zostaw / zasobnik / zamknij), zamknięcie okna (zakończ / do zasobnika), pobieranie (równoległe, limit prędkości), domyślny RAM i Java, **folder danych** (F-40, od 0.3.0 — zmienia wcześniejsze „bez zmiany folderu”), O launcherze, konto; „start z systemem” z ustaleń 2026-12-11 — brak w kodzie | R-09, R-18 | ✅ MVP (`Settings`) |
| V-08 | Aktualizacja launchera | pobieranie **w tle**, dyskretny pasek „Nowa wersja gotowa — Uruchom ponownie” (+ changelog); instalacja najpóźniej przy następnym starcie; `.deb` — tylko informacja z linkiem | R-09 | ✅ MVP (`UpdateBar`; pobieranie w tle 0.1.2) |
| V-09 | Gra uruchomiona / awaria | launcher **chowa się do zasobnika** (lub minimalizuje — wg V-07), wraca po zamknięciu gry; przy awarii pokazuje okno z rozpoznaną przyczyną (RAM / mody / Java / grafika), końcówką logu, akcjami (zmień RAM / napraw / zagraj ponownie) i „Wyślij log” (log + crash report → hub, kod zgłoszenia F-26); menu zasobnika z „Zaproś do gry” (F-35) | R-17 | ✅ MVP: okno awarii; ✅ 0.1.0: zasobnik, wysyłka logu |
| V-10 | Dashboard („Start”) | **ekran startowy**, pierwsza ikona paska bocznego: „ostatnio grane” z GRAJ, znajomi „Teraz online” z „Dołącz” (F-21, F-35), ogłoszenia (F-34), karty paczek serwera, „Twoje paczki” z kartą „Nowa paczka” (0.6.0); klik karty → V-03 / V-12 | R-04 | ✅ MVP (`Start`) |
| V-11 | Konto i skin | podgląd skina, wgranie PNG, model Classic/Slim, galeria skinów; peleryna (własny PNG lub galeria, hasło przy zmianie — [ADR-0014](../01-project/decisions/ADR-0014.md)); dane konta Blop, zmiana hasła (F-59, 1.0.3) | R-11 | ✅ 0.1.0 (skin), 0.5.0 (peleryny, galerie) — `Account` |
| V-12 | Moje paczki (lokalne) | **ikony w pasku bocznym pod paczkami serwera** (oddzielone kreską) + przycisk „+” → kreator (nazwa, loader Fabric/NeoForge/Forge/vanilla, wersja MC — pełne wydania; albo kopia paczki serwera); baner + zakładki **Przegląd / Zawartość / Ustawienia**; zakładka „+ Dodaj zawartość” jak w panelu www (od 1.0.2, F-57; Modrinth: mody, resourcepacki, shadery, okno moda), przełączniki wyłączania, „Dostępne aktualizacje (N)”; menu: Duplikuj, Zmień nazwę/ikonę, Udostępnij znajomym…, Zaproponuj adminowi…, Usuń; paczka od znajomego z „Od: <nick> · data” i panelem nowej wersji | R-20 | ✅ 0.6.0 (makieta v3), udostępnianie 0.7.0 (makieta v4); import `.mrpack` w kreatorze — 0.8.0 |

Ekran **Znajomi** (`Friends`, ikona w pasku bocznym nad ustawieniami: dodawanie po nicku, zaproszenia, co grają znajomi,
„Dołącz”/„Zaproś”, od 0.7.0 sekcja „Udostępnione Tobie” z podglądem — F-21, F-35, F-45) nie ma własnego ID `V-xx`;
w funkcjach przypisany do V-10.

### Pomysły (decyzje 2026-12-11)
- Przyjęte: status serwera gry (F-19), znajomi online (F-21), zmiana skina (F-22), dashboard (F-24).
- Odrzucone (na teraz): newsy od właściciela, galeria screenshotów, kopie zapasowe światów.
- Zmiana 2026-12-12: **ogłoszenia admina przyjęte** (F-34: pasek na Start + przypięte do paczki); dochodzi V-12 Moje paczki (lokalne, [ADR-0010](../01-project/decisions/ADR-0010.md)).
- Kopie zapasowe światów: po stronie serwera gry są w `blopctl game backup` (0.3.0); w launcherze nadal brak.

Makiety: v1 (Start/logo), v2 (V-01…V-11), v3 (V-12, 0.6.0), v4 (udostępnianie, 0.7.0) — [mockups](../05-design/mockups/README.md).

> **Słownictwo:** w UI paczka nazywa się **„serwer”** ([glossary](../01-project/glossary.md)), np. „Ustawienia serwera”.

## Wpływ na launcher

- Każdy widok → komponent w `app/src/lib/views/` i trasa w `state/app.svelte.ts` (`welcome`, `login`, `register`, `start`,
  `server` z `tab`, `local` z `tab`, `settings`, `friends`, `account`) — [app-structure](../08-architecture/app-structure.md).
- Belka tytułowa własna (Tauri `decorations: false` + `data-tauri-drag-region`), okno domyślnie 1200×720, min. 960 szer.

## Otwarte pytania

- [x] Nawigacja → **wąski pasek boczny z ikonami** (2026-12-11).
- [x] Które pomysły wchodzą do zakresu? → znajomi online, zmiana skina, dashboard (2026-12-11).
- [x] V-10 Dashboard → ekran startowy z kartami paczek, znajomymi online i „ostatnio grane” (2026-12-11).
- [x] V-12 makieta → v3 (2026-12-13), udostępnianie → v4 (2026-12-14).
- [ ] Ekran Znajomi bez własnego ID — nadać kolejne `V-13` czy zostawić pod V-10?
- [ ] V-07 „start z systemem” — brak w kodzie; dalej w planie?

### Mapa nawigacji (stan 0.7.0)
```
V-01 Powitanie ─┬─ Mam zaproszenie → rejestracja ─┐
                └─ Mam konto → V-02 Logowanie ───┴→ V-10 Start (dashboard)
Pasek boczny: [Start V-10] [ikony paczek serwera → V-03 baner + zakładki Przegląd|Mody|Zmiany|Ustawienia]
              ── [paczki lokalne → V-12 baner + Przegląd|Zawartość|Ustawienia] [+ kreator]
              … [Znajomi] [⚙ V-07] [awatar → V-11]
GRAJ → V-05 (postęp w miejscu przycisku) → gra → V-09 (zasobnik / okno awarii)
V-08 aktualizacja launchera — pasek globalny; zaproszenia do gry — pasek + powiadomienie systemowe (F-36)
```

## Powiązane

- [Wymagania](../01-project/requirements.md) — źródło widoków.
- [Funkcjonalności](features.md) — co dzieje się w każdym widoku.
- [Design system](../05-design/design-system.md), [Referencje](../05-design/design-references.md) — wygląd.
