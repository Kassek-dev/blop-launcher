---
id: design-system
title: Design system — tokeny, typografia, komponenty
category: design
status: draft
updated: 2026-12-11
depends_on: [design-references]
related: [ADR-0004, views, tech-stack-options]
sources: [https://fontsource.org/fonts/monocraft/about, https://fonts.google.com/specimen/Pixelify+Sans, https://fonts.google.com/specimen/Inter]
---

# Design system — tokeny, typografia, komponenty

> **TL;DR:** Ciemny, nowoczesny UI z akcentem Minecrafta: tła grafitowe, akcent **szmaragdowy/slime `#2fd66b`**,
> **Pixelify Sans** w logo i dużych nagłówkach, **Inter** w reszcie, promienie 6–8 px, subtelny ruch.
> Źródło prawdy: [`design-tokens.json`](design-tokens.json) → zmienne CSS w aplikacji.

## Kontekst

Etap 3 i wejście do etapu 7 (makiety). Wynika bezpośrednio z ustaleń w [design-references](design-references.md)
(discovery 2026-12-11).

## Szczegóły

### Zasady
1. **Treść paczki gra pierwsze skrzypce** — obraz tła paczki + duża nazwa + GRAJ; chrome aplikacji jest ciemny i cichy.
2. **Minecraft w detalach, nie w teksturach** — pikselowy font display, pikselowe ikony paczek, ewentualnie rendery bloków; żadnych teksturowanych przycisków.
3. **Jeden akcent** — szmaragd tylko dla akcji głównej, zaznaczenia i postępu. Reszta w skali szarości.
4. **Ruch subtelny** — 120–320 ms, bez zapętlonych animacji; jedyny „blop” to sprężysty klik GRAJ.

### Kolory (skrót; pełne w JSON)
| Token | Wartość | Użycie |
|-------|---------|--------|
| `bg.base` | `#0c0e11` | belka tytułowa, tło aplikacji |
| `bg.sidebar` | `#111419` | pasek boczny |
| `bg.surface` / `bg.elevated` | `#171b21` / `#1f242c` | panele / karty, pola |
| `border.default` | `#2e3540` | obramowania |
| `text.primary` / `secondary` / `muted` | `#e9edf2` / `#a8b1be` / `#6c7685` | tekst |
| `accent.500` | `#2fd66b` | GRAJ, zaznaczenie, postęp (tekst na nim: `text.on-accent` `#06210f`) |
| `state.*` | warning `#f5b83d`, danger `#ef5350`, info `#4aa8ff` | komunikaty |

⚠️ Kontrast do sprawdzenia narzędziem (WCAG AA) przy makietach — szczególnie `text.muted` na `bg.surface`.

### Typografia (docelowa, v0.2)
Rodziny: **Pixelify Sans** (display; OFL, polskie znaki zweryfikowane, oś `wght` 400–700), **Inter** (UI; OFL),
**JetBrains Mono** (ścieżki, argumenty JVM, kody zgłoszeń; OFL). Fonty osadzone lokalnie w aplikacji, z plikami licencji.

| Token | Font | Rozmiar / interlinia | Grubość | Odstęp liter | Użycie |
|-------|------|----------------------|---------|--------------|--------|
| `display-xl` | Pixelify Sans | 48 / 52 | 700 | 0.01em | nazwa serwera na banerze, napis na ekranie powitalnym |
| `display-lg` | Pixelify Sans | 32 / 36 | 700 | 0.04em | przycisk GRAJ, tytuły ekranów (Start, Ustawienia) |
| `display-md` | Pixelify Sans | 24 / 28 | 600 | 0.02em | nagłówki sekcji, tytuły okien dialogowych |
| `display-sm` | Pixelify Sans | 20 / 24 | 600 | 0.02em | nazwy serwerów na kartach dashboardu |
| `title` | Inter | 18 / 24 | 600 | −0.01em | tytuły paneli |
| `heading` | Inter | 16 / 22 | 600 | 0 | nagłówki grup ustawień |
| `body` | Inter | 14 / 20 | 400 | 0 | tekst domyślny |
| `body-strong` | Inter | 14 / 20 | 600 | 0 | wyróżnienia, tytuły pozycji list |
| `small` | Inter | 13 / 18 | 400 | 0 | podpowiedzi pól, linie meta |
| `caption` | Inter | 12 / 16 | 500 | 0.01em | chipy, etykiety statystyk |
| `overline` | Inter | 12 / 16 | 600 | 0.08em, WERSALIKI | etykiety sekcji („CO NOWEGO”) |
| `button` | Inter | 14 / 20 | 600 | 0.01em | przyciski (poza GRAJ) |
| `mono` | JetBrains Mono | 13 / 18 | 400 | 0 | ścieżki, argumenty JVM, kody |

Zasady:
1. Pixelify Sans **tylko ≥ 20 px** i tylko w rolach `display-*` (logo, nazwy serwerów, GRAJ, tytuły). Nigdy w akapitach ani formularzach.
2. Inter: minimum 12 px; tekst ≤ 13 px zawsze w kolorze `text.primary` lub `text.secondary` (nie `text.muted`).
3. Wielkie litery tylko w `overline` i w GRAJ.
4. Liczby w statystykach i postępie: Inter z `font-variant-numeric: tabular-nums`.
5. Długość linii tekstu ciągłego ≤ ~70 znaków (opis serwera max 560 px).
6. Tekst UI z plików tłumaczeń (PL/EN) — projektować z zapasem ~30% szerokości na wersję EN/PL.

### Kształt, odstępy, cienie, ruch
- Promienie: `sm` 4 px (tagi), `md` 6 px (przyciski, pola), `lg` 8 px (karty, panele, modale).
- Odstępy: skala 4 / 8 / 12 / 16 / 24 / 32 / 48 / 64.
- Cienie: karty delikatne; GRAJ z poświatą `shadow.play-glow`.
- Ruch: `fast` 120 ms (hover), `base` 200 ms (przejścia), `slow` 320 ms (crossfade tła paczki, parallax);
  krzywa `standard`, dla GRAJ `emphasized` (lekki overshoot).

### Układ okna
```
┌──────────────────────────────────────────────────────────────┐
│ ▣ Blop                                     — ▢ ✕ │ belka 36px (własna, przeciągalna)
├──────┬───────────────────────────────────────────────────────┤
│ [P1] │  ░░░░░░ obraz tła paczki + gradient ░░░░░░░░░░░░░░░░░ │
│ [P2] │                                                       │
│ [P3] │  NAZWA PACZKI (Pixelify 48)                           │
│      │  Fabric 1.21.1 · v1.4.0 · ● Serwer online 5/20        │
│      │  opis…                                                │
│      │  [ ▶ GRAJ ]  ⚙                                        │
│ ⚙    │  ─────────────────────────────────────────────────── │
│ (av) │  pasek postępu / changelog / news                     │
└──────┴───────────────────────────────────────────────────────┘
 72px pasek boczny: ikony paczek (wybrana z zieloną belką), na dole ustawienia + awatar konta
```

### Komponenty (lista do makiet)
| Komponent | Warianty / stany |
|-----------|------------------|
| `TitleBar` | logo, obszar przeciągania, min/max/zamknij |
| `Sidebar` + `PackIcon` | domyślny, hover (tooltip z nazwą), wybrany (zielony wskaźnik), aktualizacja dostępna (kropka) |
| `PackBanner` | tło + scrim, nazwa, meta (loader, wersja), status serwera, opis |
| `PlayButton` | Graj / Aktualizuj i graj / Instalowanie… (postęp) / Gra uruchomiona / Błąd |
| `ProgressBar` | określony, nieokreślony; z etykietą (plik, MB/s) |
| `ServerStatus` | online (liczba graczy), offline, nieznany |
| `Changelog` | lista zmian wersji paczki |
| `Button` | primary (akcent), secondary, ghost, danger; rozmiary sm/md/lg |
| `Input`, `PasswordInput`, `InviteCodeInput` | normal, focus (glow), error |
| `Slider` (RAM) | z wartością i ostrzeżeniem |
| `Toggle`, `Select`, `Tabs` | |
| `Modal`, `Toast` | info / sukces / ostrzeżenie / błąd |
| `AccountAvatar` | głowa skina (pikselowa), menu konta |
| `Logo` | **wariant A „Kropla”**: znak + napis, sam znak (48/32/16 px), znak ciemny na akcencie |

## Wpływ na launcher

- Tokeny generowane do `:root { --color-accent-500: … }` w aplikacji (skrypt w etapie 8/9).
- Framework UI: **Svelte 5** — [ADR-0004](../01-project/decisions/ADR-0004.md) (wbudowane przejścia pasują do subtelnego ruchu).
- Belka tytułowa: Tauri `decorations: false` + `data-tauri-drag-region`.
- Obrazy tła paczek dostarcza VPS (pole w `catalog.json`/manifeście) — [modpack-manifest](../03-modding/modpack-manifest.md).

## Otwarte pytania

- [x] Pixelify Sans: licencja **OFL** (METADATA.pb google/fonts), **wszystkie polskie znaki obecne** (sprawdzone fontTools na `PixelifySans[wght].ttf`, 574 glify, oś `wght` 400–700) — 2026-12-11.
- [ ] Monocraft: polskie znaki — sprawdzić przy konsoli (po MVP).
- [ ] Kontrast WCAG AA dla wszystkich par tekst/tło — przy makietach.
- [x] Logo → **wariant A „Kropla”** (zielona pikselowa kropla z oczami, siatka 12×12 + napis „Blop” Pixelify Sans / „LAUNCHER” Inter) — wybór właściciela 2026-12-11; źródło SVG w [mockups/v1-home/Logo.dc.html](mockups/v1-home/Logo.dc.html). Do zrobienia: eksport SVG/ICO/PNG.
- [ ] `text.muted` `#6c7685` na `bg.surface` ma ok. 3,9:1 — używać tylko ≥24 px lub dekoracyjnie; drobny tekst → `text.secondary`.
- [x] Ikony UI → **Lucide** (ISC, `lucide-svelte`) w interfejsie; pikselowe grafiki tylko w ikonach serwerów, logo i awatarach (2026-12-11).

## Powiązane

- [Referencje](design-references.md) — wejście (ustalenia właściciela).
- [ADR-0004](../01-project/decisions/ADR-0004.md) — framework UI.
- [Widoki](../07-product/views.md) — konsumenci komponentów.
- [Technologie](../06-tech/tech-stack-options.md) — implementacja tokenów.
