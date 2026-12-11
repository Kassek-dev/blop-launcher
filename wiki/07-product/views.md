---
id: views
title: Lista widoków
category: product
status: stub
updated: 2026-12-11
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
| V-01 | Pierwsze uruchomienie / onboarding | powitanie, kod/link zaproszenia → rejestracja konta Blop, opcjonalnie import nicku premium | R-11, R-14 | do ustalenia |
| V-02 | Logowanie / wybór konta | konto Blop (login + hasło) lub „Zaloguj przez Microsoft” (OIDC Drasl) | R-11, R-13 | do ustalenia |
| V-03 | Strona główna / lista paczek | pasek boczny z ikonami paczek + duży baner wybranej paczki (tło, nazwa, status serwera, GRAJ) — [design-system](../05-design/design-system.md) | R-04, R-05 | układ ustalony 2026-12-11 |
| V-04 | Szczegóły paczki | opis, changelog, lista modów, wersja, serwer | R-05, R-07 | do ustalenia |
| V-05 | Instalacja / synchronizacja (postęp) | postęp pobierania, plan zmian, błędy | R-06, R-07 | do ustalenia |
| V-06 | Ustawienia paczki | RAM, JVM, Java, mody opcjonalne | R-08 | do ustalenia |
| V-07 | Ustawienia launchera | konto, folder danych, język, aktualizacje | R-09 | do ustalenia |
| V-08 | Aktualizacja launchera | dostępna wersja, changelog, restart | R-09 | do ustalenia |
| V-09 | Gra uruchomiona / konsola | status gry, logi, crash report | — | do ustalenia |

### Pomysły do omówienia
Newsy od właściciela, ~~status serwera gry~~ (przyjęte → F-19), screenshoty, lista znajomych online, zarządzanie światami/backupami, skiny.

## Wpływ na launcher

- Każdy widok → komponent/route w aplikacji; nawigacja ustalana w etapie 8.

## Otwarte pytania

- [x] Nawigacja → **wąski pasek boczny z ikonami** (2026-12-11).
- [ ] Które pomysły z listy wchodzą do zakresu?

## Powiązane

- [Wymagania](../01-project/requirements.md) — źródło widoków.
- [Funkcjonalności](features.md) — co dzieje się w każdym widoku.
- [Design system](../05-design/design-system.md), [Referencje](../05-design/design-references.md) — wygląd.
