---
id: design-references
title: Referencje wizualne
category: design
status: verified
updated: 2026-12-14
depends_on: [vision]
related: [design-system, launcher-references, views]
sources: [https://fontsource.org/fonts/pixelify-sans, https://v2.tauri.app/learn/window-customization/]
---

# Referencje wizualne

> **TL;DR:** Zbiór referencji (launchery, aplikacje, gry, strony), które właściciel lubi lub odrzuca, wraz z
> tym, *co konkretnie* się podoba. Wejście do [design-system](design-system.md). Wypełniane w etapie 3 przez `/discovery-loop`.

## Kontekst

Styl musi wynikać z ustalonych w sesji referencji i odpowiedzi właściciela, a nie z domysłów.

## Szczegóły

### Ustalony kierunek (discovery 2026-12-11)
| Aspekt | Decyzja | Referencje |
|--------|---------|------------|
| Klimat | **Nowoczesny z akcentem Minecraft** — czysty ciemny UI, minecraftowe detale (pikselowe ikony, rendery bloków, pikselowy font tylko w logo/nagłówkach) | Modrinth App, Steam |
| Motyw | **Tylko ciemny** | Steam, Modrinth App, Prism (dark) |
| Ekran główny | **Duża wybrana paczka + lista pozostałych** — baner z tłem, opisem i dużym przyciskiem GRAJ; tego samego dnia (pętla widoków) doszedł ekran startowy „Start” z kartami paczek (V-10), baner został widokiem paczki | Battle.net, Epic Games Launcher |
| Akcent | **Zielony szmaragd / slime** — przycisk GRAJ, zaznaczenia, paski postępu | szmaragd, slime z MC; nawiązanie do „blop” |
| Typografia | **Pikselowy font display** (logo, nazwa paczki, GRAJ) + **bezszeryfowy** do reszty → wybrane **Pixelify Sans** (OFL) + **Inter** | Monocraft / Minecraftia jako inspiracja; wybrany font ma licencję OFL-1.1 |
| Nawigacja | **Wąski pasek boczny z ikonami** — ikony paczek (wybrana podświetlona), na dole ustawienia i awatar konta | Discord, Modrinth App |
| Okno | **Własna belka tytułowa** (frameless), logo + min/max/zamknij, spójnie na Win/Linux | Discord, Modrinth App |
| Kształt | **Lekko zaokrąglone 6–8 px** | Modrinth App, Discord |
| Fonty | **Pixelify Sans** (display), Inter (body), Monocraft (konsola) — w kodzie 0.7.0 tekst stałej szerokości to **JetBrains Mono**, widoku konsoli brak | zob. [design-system](design-system.md) |
| Logo | **A „Kropla”** — pikselowa zielona kropla z oczami (wybrana 2026-12-11 z 3 propozycji); pliki logo i wersja z napisem w 0.8.0 ([ADR-0018](../01-project/decisions/ADR-0018.md)) | [makieta v1](mockups/README.md) |
| Tło / ruch | **Statyczny obraz tła per paczka** (screenshot) z gradientem + subtelne przejścia/parallax; bez obrazu — pikselowy krajobraz generowany z id paczki | Battle.net |

Odrzucone kierunki: pełny styl menu MC (tekstury, pikselowe przyciski), neutralny bez MC, „żelkowy” zabawny styl;
jasny motyw; siatka kart i kompaktowa lista jako główny ekran.

### Referencje szczegółowe (do uzupełnienia)
| # | Referencja | Link / zrzut | Co się podoba | Czego unikać |
|---|------------|--------------|---------------|--------------|
| 1 | | | | |

Zrzuty ekranu i pliki referencyjne: `wiki/05-design/refs/` (lokalnie).

### Pytania do pętli Q&A (etap 3)
1. ~~Klimat~~ → nowoczesny z akcentem MC.
2. ~~Motyw~~ → tylko ciemny.
3. ~~Akcent~~ → zielony szmaragd/slime. ~~Logo~~ → A „Kropla” (2026-12-11).
4. ~~Typografia~~ → pikselowy display + bezszeryfowy.
5. ~~Gęstość~~ → duży baner wybranej paczki + lista.
6. ~~Animacje~~ → statyczny obraz + subtelne animacje.
7. Launchery, które się podobają / nie podobają (zob. [launcher-references](../04-launcher/launcher-references.md)) — bez osobnej rundy; kierunek wyżej wystarczył do makiet v1–v4.

## Wpływ na launcher

- Ustalenia stąd → tokeny w [design-system](design-system.md) → makiety v1–v4 (`mockups/`) → aplikacja (`app/src/lib/design/`).
- Nowe widoki projektujemy w tym samym kierunku; zmiana kierunku = nowa runda `/discovery-loop design`.

## Otwarte pytania

- [x] Klimat, motyw, układ ekranu głównego, akcent (2026-12-11).
- [x] Typografia, nawigacja, ramka okna, tło/animacje (2026-12-11).
- [x] Kształt 6–8 px, font Pixelify Sans, logo → propozycje w etapie 7 (2026-12-11).
- [ ] Referencje szczegółowe (zrzuty) — opcjonalnie, przy makietach.

## Powiązane

- [Wizja](../01-project/vision.md) — ton produktu.
- [Design system](design-system.md) — przełożenie referencji na tokeny.
- [Launchery — referencje](../04-launcher/launcher-references.md) — inspiracje z branży.
- [Widoki](../07-product/views.md) — gdzie styl zostanie zastosowany.
