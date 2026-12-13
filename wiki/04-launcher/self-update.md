---
id: self-update
title: Samoaktualizacja launchera
category: launcher
status: draft
updated: 2026-12-13
depends_on: []
related: [tech-stack-options, architecture-overview]
sources: [https://v2.tauri.app/plugin/updater/, https://www.electron.build/auto-update]
---

# Samoaktualizacja launchera

> **TL;DR:** Launcher sprawdza GitHub Releases, pobiera nową wersję, weryfikuje podpis i instaluje. Mechanizm
> zależy od wybranej technologii — Tauri i Electron mają gotowe updatery współpracujące z GitHub Releases.

## Kontekst

Realizuje [R-09](../01-project/requirements.md). Znajomi nie będą ręcznie pobierać nowych wersji —
launcher musi aktualizować się sam, bezpiecznie.

## Szczegóły

### Przepływ
1. Przy starcie (i co X godzin): pobierz metadane najnowszego wydania
   (`GET https://api.github.com/repos/<owner>/<repo>/releases/latest` lub plik `latest.json` w assetach release).
2. Porównaj wersję (semver). Jeśli nowsza → pokaż informację / changelog.
3. Pobierz pakiet dla platformy, **zweryfikuj podpis** (klucz publiczny wbudowany w aplikację).
4. Zainstaluj i zrestartuj (lub przy następnym zamknięciu).

### Gotowe rozwiązania
| Stos | Mechanizm | Podpis |
|------|-----------|--------|
| Tauri 2 | `tauri-plugin-updater`, `latest.json` w release | wymagany podpis minisign (klucz w CI) |
| Electron | `electron-updater` (electron-builder), `latest.yml` | podpis kodu platformy (macOS wymagany) |
| Inne (.NET, JVM) | Velopack / własny | własny |

### Podpisywanie kodu platformy
- **Windows**: bez certyfikatu code-signing SmartScreen pokaże ostrzeżenie „nieznany wydawca”. Dla grupy
  znajomych akceptowalne na start.
- **macOS**: bez notaryzacji (Apple Developer, płatne) aplikacja jest blokowana przez Gatekeeper.
- **Linux**: AppImage (z obsługą aktualizacji) lub paczki.

### Kanały
Bez kanałów w MVP (decyzja 2026-12-11); betę realizują pre-release na GitHub. Pipeline: [ci-release](../08-architecture/ci-release.md).

## Wpływ na launcher

- CI (GitHub Actions) buduje i podpisuje wydania dla każdej platformy, publikuje release + plik metadanych.
- Klucz prywatny podpisu tylko w sekretach CI.
- Wybór technologii ([tech-stack-options](../06-tech/tech-stack-options.md)) przesądza o implementacji.

## Otwarte pytania

- [x] Repo GitHub publiczne czy prywatne? → **publiczne** `Kassek-dev/blop-launcher` (2026-12-11) — release'y pobierane bez tokenu.
- [x] Aktualizacja wymuszona czy opcjonalna? → **pobieranie w tle, instalacja przy restarcie** (pasek „Uruchom ponownie”; najpóźniej przy następnym starcie), 2026-12-11.
- [x] Certyfikat code signing (Windows) → **nie na razie** (2026-12-11); instrukcja instalacji opisze ostrzeżenie SmartScreen. Aktualizacje podpisane kluczem Tauri (minisign).
- [x] Linux → **AppImage (auto-update) + .deb + AUR `blop-launcher-bin`** (te dwa: informacja o nowej wersji), Windows NSIS per-user (2026-12-11, [ADR-0008](../01-project/decisions/ADR-0008.md)).
  Zmiana 2026-12-13: **AUR odrzucony**, zamiast niego skrypt `install-launcher.sh` (AppImage + skrót w menu, aktualizuje się sam jak AppImage).

## Powiązane

- [Opcje technologii](../06-tech/tech-stack-options.md) — od tego zależy mechanizm.
- [Architektura — przegląd](../08-architecture/architecture-overview.md) — GitHub Releases jako komponent systemu.
