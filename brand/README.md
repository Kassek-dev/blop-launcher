# Grafiki Blop

Wszystko w tym folderze i ikony aplikacji (`app/src-tauri/icons/`) generuje **`python3 tools/brand.py`** z jednej
mapy pikseli logo „Kropla” 12×12 (ta sama co w `app/src/lib/components/Logo.svelte`). Po zmianie mapy albo kolorów
uruchom skrypt ponownie i zacommituj wynik. Wymaga: `fontTools` + `brotli`, `Pillow`, `rsvg-convert` (librsvg) i
`npm ci` w `app/` (fonty z `@fontsource-variable`).

| Plik | Do czego |
|------|----------|
| `logo.svg` | kropla na przezroczystym tle (12×12, skaluje się bez rozmycia) |
| `logo-dark.svg`, `logo-light.svg` | kropla na kaflu: ciemnym (`#0c0e11`) i jasnym |
| `logo.ico`, `png/logo-<rozmiar>.png` | 16…1024 px, piksele bez wygładzania |
| `wordmark-dark.svg`, `wordmark-light.svg` (+ `png/`) | kropla + „Blop” (Pixelify Sans 600, kontury — bez fontu) na ciemne / jasne tło |
| `social-preview.svg`, `png/social-preview.png` | podgląd repo na GitHubie, 1280×640 |

**Podgląd repo na GitHubie** wgrywa się ręcznie: Settings → General → Social preview → `png/social-preview.png`.

Kolory: `wiki/05-design/design-tokens.json`. Fonty: SIL OFL 1.1 — [licenses/](../licenses/README.md).
