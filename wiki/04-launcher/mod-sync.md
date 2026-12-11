---
id: mod-sync
title: Synchronizacja paczki z manifestem
category: launcher
status: draft
updated: 2026-12-11
depends_on: [modpack-manifest, mc-game-files]
related: [modrinth-api, curseforge-api, instance-settings]
sources: []
---

# Synchronizacja paczki z manifestem

> **TL;DR:** Launcher porównuje manifest z VPS z lokalnym stanem instancji (`instance.json`), wylicza plan
> (pobierz / zaktualizuj / usuń / zostaw) i stosuje go atomowo, nie ruszając plików dodanych przez gracza.

## Kontekst

Realizuje [R-07](../01-project/requirements.md). Właściciel aktualizuje paczkę na VPS, a gracze przy następnym
uruchomieniu mają dokładnie ten sam zestaw modów — warunek bezproblemowej gry na wspólnym serwerze.

## Szczegóły

### Stan lokalny `instance.json`
Obowiązujący schemat: `schemas/instance.schema.json` (przykład w `schemas/examples/instance.json`). Szkic:
```json
{
  "packId": "survival-2027",
  "installedVersion": "1.3.0",
  "managedFiles": {
    "mods/sodium.jar": { "sha512": "…", "source": "manifest" },
    "config/sodium-options.json": { "sha1": "…", "policy": "if-unmodified" }
  },
  "optionalEnabled": ["mods/xaeros-minimap.jar"],
  "settings": { "memory": { "max": 8192 } }
}
```

### Algorytm (wysoki poziom)
1. Pobierz `catalog.json` + `.sig` → sprawdź podpis Ed25519 i `serial` → manifest (sprawdź sha256 z katalogu) — [ADR-0006](../01-project/decisions/ADR-0006.md).
2. Jeśli `manifest.version == installedVersion` i szybka weryfikacja OK → nic do zrobienia.
3. Zbuduj plan:
   - plik w manifeście, brak lokalnie → **pobierz**,
   - plik w manifeście, inny hash → **zaktualizuj**,
   - plik w `managedFiles`, brak w manifeście → **usuń** (tylko pliki zarządzane!),
   - plik niezarządzany w `mods/` → **usuń** (F-20); w pozostałych folderach → **zostaw**,
   - overrides wg `policy`.
4. Pokaż podsumowanie (changelog, liczba plików, rozmiar) — opcjonalnie wymagaj potwierdzenia.
5. Pobierz do `staging/`, zweryfikuj hashe, potem przenieś na miejsce; zaktualizuj `instance.json` na końcu.
6. Błąd w trakcie → instancja zostaje w poprzedniej wersji.

### Cache
Pliki adresowane hashem (`shared/cache/<sha1>`) — ta sama wersja moda w kilku paczkach pobierana raz
(hardlink/kopia do instancji).

## Wpływ na launcher

- Moduł `SyncPlanner` (czysta logika, testy jednostkowe) + `SyncExecutor` (I/O).
- Przy starcie gry: szybkie sprawdzenie wersji; pełna weryfikacja hashy na żądanie („Napraw”).
- Tryb offline: jeśli VPS niedostępny, pozwól grać na ostatniej wersji (z ostrzeżeniem).
- Zarządzanie modami opcjonalnymi w ustawieniach paczki.

## Otwarte pytania

- [x] Aktualizacja automatyczna czy z potwierdzeniem? → **automatycznie przy „Graj” + changelog** ([R-15](../01-project/requirements.md), 2026-12-11).
- [x] Czy gracz może dodawać własne mody? → **nie** ([R-16](../01-project/requirements.md), 2026-12-11). Pliki niezarządzane w `mods/` → **usuwane automatycznie** (F-20, 2026-12-11); w innych folderach (np. `resourcepacks/`, `screenshots/`, `saves/`) zostają.
- [x] Rollback → **nie w MVP**; zawsze najnowsza wersja, admin publikuje poprawkę (ewentualnie `pack-builder rollback` po MVP) (2026-12-11, [ADR-0006](../01-project/decisions/ADR-0006.md)).

## Powiązane

- [Manifest paczki](../03-modding/modpack-manifest.md) — wejście synchronizacji.
- [Pliki gry](../02-minecraft/mc-game-files.md) — ten sam wzorzec pobierania i weryfikacji.
- [Modrinth API](../03-modding/modrinth-api.md), [CurseForge API](../03-modding/curseforge-api.md) — źródła plików.
- [Ustawienia instancji](instance-settings.md) — przechowywane obok stanu sync.
