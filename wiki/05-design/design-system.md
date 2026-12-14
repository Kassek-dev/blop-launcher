---
id: design-system
title: Design system — tokeny, typografia, komponenty
category: design
status: verified
updated: 2026-12-14
depends_on: [design-references]
related: [ADR-0004, views, tech-stack-options]
sources: [https://fontsource.org/fonts/monocraft/about, https://fonts.google.com/specimen/Pixelify+Sans, https://fonts.google.com/specimen/Inter, https://fontsource.org/fonts/pixelify-sans, https://v2.tauri.app/learn/window-customization/]
---

# Design system — tokeny, typografia, komponenty

> **TL;DR:** Ciemny, nowoczesny UI z akcentem Minecrafta: tła grafitowe, akcent **szmaragdowy/slime `#2fd66b`**,
> **Pixelify Sans** w logo i dużych nagłówkach, **Inter** w reszcie, promienie 6–8 px, subtelny ruch.
> Źródło prawdy: [`design-tokens.json`](design-tokens.json) → `tools/design_tokens.py` → `app/src/lib/design/tokens.css`
> (zmienne `--…` + klasy `.t-*`, zgodność sprawdzana w CI). Stan opisany na wydanie 0.7.0.

## Kontekst

Etap 3 i wejście do etapu 7 (makiety). Wynika bezpośrednio z ustaleń w [design-references](design-references.md)
(discovery 2026-12-11).

## Szczegóły

### Zasady
1. **Treść paczki gra pierwsze skrzypce** — obraz tła paczki + duża nazwa + GRAJ; chrome aplikacji jest ciemny i cichy.
2. **Minecraft w detalach, nie w teksturach** — pikselowy font display, pikselowe ikony paczek (generowane przedmioty, F-41), pikselowe tła zastępcze; żadnych teksturowanych przycisków.
3. **Jeden akcent** — szmaragd tylko dla akcji głównej, zaznaczenia i postępu. Reszta w skali szarości.
4. **Ruch subtelny** — 120–320 ms, bez zapętlonych animacji; „blop” to sprężysty klik GRAJ i podskok ikony-przedmiotu po najechaniu (F-41); `prefers-reduced-motion` wyłącza animacje.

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

Kontrast WCAG AA — formalna weryfikacja **odrzucona** przez właściciela 2026-12-14 ([ADR-0018](../01-project/decisions/ADR-0018.md) pkt 9: aplikacja tylko dla znajomych); zasada typograficzna nr 2 (drobny tekst nie w `text.muted`) zostaje.

### Typografia (docelowa, v0.2)
Rodziny: **Pixelify Sans** (display; OFL, polskie znaki zweryfikowane, oś `wght` 400–700), **Inter** (UI; OFL),
**JetBrains Mono** (ścieżki, argumenty JVM, kody zgłoszeń; OFL). Fonty osadzone lokalnie: pakiety npm `@fontsource-variable/{pixelify-sans,inter,jetbrains-mono}`,
w `app/src/lib/design/fonts.css` zestawy `latin` + `latin-ext` (polskie znaki), `font-display: block`; CSP `font-src 'self'`.
Teksty licencji w repo i w „O programie” — zakres 0.8.0 ([ADR-0018](../01-project/decisions/ADR-0018.md) pkt 7).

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
- Okno: domyślnie 1200×720, minimum 960×600 (`tauri.conf.json`, tokeny `layout.window-*`).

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
 72px pasek boczny: Start, ikony paczek serwera (wybrana z zieloną belką), kreska, paczki lokalne, „+”,
 na dole Znajomi (plakietka), ustawienia + awatar konta
```

### Komponenty (lista z makiet → implementacja 0.7.0)
| Komponent (makieta) | Warianty / stany | W kodzie (`app/src/lib/`) |
|---------------------|------------------|---------------------------|
| `TitleBar` | logo, obszar przeciągania, min/max/zamknij | `components/TitleBar.svelte` |
| `Sidebar` + `PackIcon` | domyślny, hover (tooltip z nazwą), wybrany (zielony wskaźnik), aktualizacja dostępna (kropka); od 0.6.0 sekcja paczek lokalnych | `Sidebar`, `PackIcon` (generowany przedmiot, `design/packIcon.ts`), `LocalIcon` |
| `PackBanner` | tło + scrim, nazwa, meta (loader, wersja), status serwera, opis | `ServerBanner`, `LocalBanner`, `PackArt` (baner z katalogu albo pikselowy krajobraz z id) |
| `PlayButton` | Graj / Aktualizuj i graj / Instalowanie… (postęp) / Gra uruchomiona / Błąd | klasa `.play` w `design/components.css` |
| `ProgressBar` | określony, nieokreślony; z etykietą (plik, MB/s) | klasa `.bar`, `InstallSteps` |
| `ServerStatus` | online (liczba graczy), offline, nieznany | `ServerStatus` |
| `Changelog` | lista zmian wersji paczki | `Changelog` |
| `Button` | primary (akcent), secondary, ghost, danger; rozmiary sm/md/lg | klasa `.btn` |
| `Input`, `PasswordInput`, `InviteCodeInput` | normal, focus (glow), error | klasy `.input`, `.field`, `.hint` |
| `Slider` (RAM) | z wartością i ostrzeżeniem | w widokach ustawień |
| `Toggle`, `Select`, `Tabs` | | klasy `.switch`, `.seg`, `.chip` |
| `Modal`, `Toast` | info / sukces / ostrzeżenie / błąd | `.alert`, `.panel`; okna: `CrashDialog`, `JoinDialog`, `LocalDialogs`, `ShareDialog`, `ShareAccept`, `ShareUpdate` |
| `AccountAvatar` | głowa skina (pikselowa), menu konta | `Avatar`, `SkinPreview`, `CapePanel` |
| `Logo` | **wariant A „Kropla”**: znak + napis, sam znak (48/32/16 px), znak ciemny na akcencie | `Logo`, `assets/logo.svg` |
| — (doszły później) | ogłoszenia, pasek aktualizacji, „Dołącz”/„Zaproś”, lista modów, panel Modrinth, kreator paczki | `Announcements`, `UpdateBar`, `JoinButton`, `InviteButton`, `ModsList`, `ModrinthPanel`, `LocalCreate` |

## Wpływ na launcher

- Tokeny generowane do `:root { --color-accent-500: … }` i klas `.t-<rola>` przez `tools/design_tokens.py`; plik `tokens.css` nie
  jest edytowany ręcznie, CI uruchamia `--check`. Style bazowe: `design/base.css`, klasy wspólne: `design/components.css`.
- Framework UI: **Svelte 5** — [ADR-0004](../01-project/decisions/ADR-0004.md) (wbudowane przejścia pasują do subtelnego ruchu).
- Belka tytułowa: Tauri `decorations: false` + `data-tauri-drag-region` (atrybut działa tylko na elemencie, na którym go ustawiono).
- Obrazy tła i ikony paczek serwera dostarcza serwer (zasoby katalogu, sha256; `blopctl pack icon|banner`) — [modpack-manifest](../03-modding/modpack-manifest.md);
  bez nich launcher rysuje pikselowy krajobraz i ikonę-przedmiot z id paczki.

## Otwarte pytania

- [x] Pixelify Sans: licencja **OFL** (METADATA.pb google/fonts), **wszystkie polskie znaki obecne** (sprawdzone fontTools na `PixelifySans[wght].ttf`, 574 glify, oś `wght` 400–700) — 2026-12-11.
- [ ] Monocraft: polskie znaki — sprawdzić przy konsoli (po MVP). Stan 0.7.0: Monocraft nie jest używany (mono = JetBrains Mono), widoku konsoli brak.
- [x] Kontrast WCAG AA dla wszystkich par tekst/tło → **odrzucone** (właściciel, 2026-12-14, [ADR-0018](../01-project/decisions/ADR-0018.md) pkt 9).
- [x] Logo → **wariant A „Kropla”** (zielona pikselowa kropla z oczami, siatka 12×12 + napis „Blop” Pixelify Sans / „LAUNCHER” Inter) — wybór właściciela 2026-12-11; źródło SVG w [mockups/v1-home/Logo.dc.html](mockups/v1-home/Logo.dc.html). Eksport SVG (jasne/ciemne tło), PNG, ICO, ikony aplikacji z jednego źródła i logo z napisem — zakres 0.8.0 ([ADR-0018](../01-project/decisions/ADR-0018.md) pkt 7).
- [x] `text.muted` `#6c7685` na `bg.surface` ma ok. 3,9:1 (szacunek, bez formalnej weryfikacji) → zasada: tylko ≥24 px lub dekoracyjnie; drobny tekst → `text.secondary`.
- [x] Ikony UI → **Lucide** (ISC, `lucide-svelte`) w interfejsie; pikselowe grafiki tylko w ikonach serwerów, logo i awatarach (2026-12-11).
- [ ] Rozbieżność z kodem: w 0.7.0 `lucide-svelte` nie ma w zależnościach `app/package.json` — ikony UI to własne SVG inline
  (pikselowe lub obrysowe). Zostawić tak czy wrócić do Lucide?

## Powiązane

- [Referencje](design-references.md) — wejście (ustalenia właściciela).
- [ADR-0004](../01-project/decisions/ADR-0004.md) — framework UI.
- [Widoki](../07-product/views.md) — konsumenci komponentów.
- [Technologie](../06-tech/tech-stack-options.md) — implementacja tokenów.
