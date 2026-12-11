---
id: design-system
title: Design system — tokeny, typografia, komponenty
category: design
status: stub
updated: 2026-12-11
depends_on: [design-references]
related: [views, tech-stack-options]
sources: []
---

# Design system — tokeny, typografia, komponenty

> **TL;DR:** Kolory, typografia, odstępy, promienie, cienie i biblioteka komponentów launchera. Źródło prawdy
> zapisane też jako `design-tokens.json` (powstanie w etapie 3), z którego korzysta aplikacja.

## Kontekst

Etap 3 i 7. Spójny system pozwala zbudować makiety, a potem aplikację bez ponownego ustalania stylu.

## Szczegóły

### Tokeny (do ustalenia)
- **Kolory**: tło (bg/surface/elevated), tekst (primary/secondary/muted), akcent, stany (success/warning/danger/info).
- **Typografia**: rodziny (display / body / mono), skala rozmiarów, grubości, line-height.
- **Odstępy**: skala (np. 4/8/12/16/24/32/48).
- **Kształt**: promienie, obramowania, cienie.
- **Ruch**: czasy i krzywe animacji.

### Komponenty (wstępna lista)
Przycisk (primary „Graj” / secondary / ghost), karta paczki, pasek postępu (pobieranie/sync), toast/powiadomienie,
modal, pole tekstowe, suwak RAM, przełącznik, lista modów, awatar/skin konta, pasek boczny nawigacji, okno tytułowe (frameless?).

### Pliki docelowe
- `wiki/05-design/design-tokens.json` — tokeny w formacie neutralnym (do wygenerowania CSS/innych).
- `wiki/05-design/mockups/` — kopie artefaktów z etapu 7.

## Wpływ na launcher

- Tokeny eksportowane do kodu aplikacji (np. CSS variables) — sposób zależy od [technologii](../06-tech/tech-stack-options.md).

## Otwarte pytania

- [ ] Wszystkie wartości — po zamknięciu [referencji](design-references.md).
- [ ] Licencje fontów (np. fonty pikselowe) — muszą pozwalać na osadzenie w aplikacji.

## Powiązane

- [Referencje](design-references.md) — wejście.
- [Widoki](../07-product/views.md) — konsumenci komponentów.
- [Technologie](../06-tech/tech-stack-options.md) — implementacja tokenów.
