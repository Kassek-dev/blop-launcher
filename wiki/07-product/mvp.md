---
id: mvp
title: Zakres MVP
category: product
status: stub
updated: 2026-12-11
depends_on: [features]
related: [requirements, architecture-overview]
sources: []
---

# Zakres MVP

> **TL;DR:** Minimalny zestaw funkcji, z którym znajomi mogą realnie grać: logowanie (premium + offline),
> lista paczek z VPS, instalacja + sync, ustawienia RAM, uruchomienie gry, self-update. Do potwierdzenia w etapie 6.

## Kontekst

Etap 6. MVP ma dostarczyć wartość jak najszybciej i zweryfikować najryzykowniejsze elementy
(logowanie MS z zatwierdzeniem Mojang, instalacja loaderów, sync).

## Szczegóły

### Kandydaci (z [features](features.md), priorytet Must)
F-01, F-02, F-03, F-04, F-05, F-06, F-07, F-08.

### Proponowane ograniczenia MVP (do decyzji)
- Jeden lub dwa loadery (np. Fabric + NeoForge).
- Jedna platforma docelowa na start (np. Windows) + Linux jeśli tani.
- Bez modów opcjonalnych, bez wielu kont.
- Manifest budowany ręcznie/półautomatycznie przez prosty skrypt.

### Kryteria „gotowe”
- [ ] Znajomy bez wiedzy technicznej instaluje launcher i wchodzi do gry w < 10 min (poza czasem pobierania).
- [ ] Zmiana manifestu na VPS → u gracza aktualizacja przy następnym uruchomieniu.
- [ ] Nowa wersja launchera na GitHub → automatyczna aktualizacja.

## Wpływ na launcher

- Zakres MVP decyduje o kolejności prac w etapie 9 i o tym, co musi być w architekturze od początku (np. sync), a co może dojść później.

## Otwarte pytania

- [ ] Potwierdzenie listy i ograniczeń przez właściciela (ADR).

## Powiązane

- [Funkcjonalności](features.md) — źródło.
- [Wymagania](../01-project/requirements.md) — pokrycie.
- [Architektura](../08-architecture/architecture-overview.md) — co musi wspierać MVP.
