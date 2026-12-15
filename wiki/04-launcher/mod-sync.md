---
id: mod-sync
title: Synchronizacja paczki z manifestem
category: launcher
status: verified
updated: 2026-12-14
depends_on: [modpack-manifest, mc-game-files]
related: [modrinth-api, curseforge-api, instance-settings]
sources: [https://docs.modrinth.com/api/operations/getversion/, https://docs.curseforge.com/rest-api/]
---

# Synchronizacja paczki z manifestem

> **TL;DR:** Przy każdym „Graj” launcher pobiera zweryfikowany manifest (podpisany katalog → sha256), skanuje
> pliki instancji, wylicza plan (pobierz / usuń / nowe `managedFiles`) i stosuje go przez `.staging/`;
> `instance.json` zapisuje dopiero po sukcesie. Weryfikacja plików po **sha1 + rozmiarze**. Obce `mods/*.jar`
> są usuwane (F-20), inne pliki gracza zostają.

## Kontekst

Realizuje [R-07](../01-project/requirements.md). Właściciel aktualizuje paczkę na VPS, a gracze przy następnym
uruchomieniu mają dokładnie ten sam zestaw modów — warunek bezproblemowej gry na wspólnym serwerze.

## Szczegóły

Opis zgodny z kodem: `app/crates/blop-core/src/sync.rs` (planer i wykonanie), `play.rs` (`prepare_pack` — cała
ścieżka „Graj”), `instance.rs` (stan), `packs/mod.rs` (katalog i manifest).

### Stan lokalny `instances/<id>/instance.json`
Obok leży `playtime.json` (czas gry, F-50, `playtime.rs`) — osobno, bo synchronizacja i naprawa przepisują `instance.json`.
Schemat: `schemas/instance.schema.json` (przykład: `schemas/examples/instance.json`, test round-trip w `instance.rs`).
Wymagane: `schemaVersion` (=1), `packId`, `installedVersion` (semver), `manifestSha256`, `minecraft`, `loader`,
`managedFiles`. Opcjonalne: `installedAt`, `lastPlayed`, `optional` (ścieżka → włączony), `settings`
(nadpisania gracza — [instance-settings](instance-settings.md)).
```json
{
  "schemaVersion": 1,
  "packId": "survival-2027",
  "installedVersion": "1.3.0",
  "manifestSha256": "cba06b57…",
  "minecraft": "1.21.4",
  "loader": { "type": "fabric", "version": "0.16.9" },
  "managedFiles": {
    "mods/sodium-fabric-0.6.4+mc1.21.4.jar": { "kind": "file", "sha1": "86f7e4…", "size": 1200000 },
    "options.txt": { "kind": "override", "sha1": "84a516…", "size": 4210, "policy": "once" }
  },
  "optional": { "mods/xaeros-minimap-25.0.0.jar": true },
  "settings": { "memoryMb": 8192 }
}
```
Wpis `managedFiles`: `kind` (`file` | `override`), `sha1`, `size`, `policy` (tylko override). Kluczem jest ścieżka
względna w `.minecraft` instancji. Zapis atomowy (`.tmp` + `rename`).

### Przepływ „Graj” (`prepare_pack`)
1. Katalog: `catalog.json` + `catalog.json.sig` → podpis Ed25519 (zaufane klucze wkompilowane w launcher) i
   `serial` ≥ najwyższy widziany (z `settings.json` `seenCatalogSerial` i `cache/catalog.serial`) — ochrona przed
   cofnięciem; kopia w `<data>/cache/` na offline ([ADR-0006](../01-project/decisions/ADR-0006.md)).
2. Manifest z URL wpisu katalogu → sha256 + rozmiar zgodne z `manifest` w katalogu, `id`/`version` zgodne z wpisem,
   wszystkie ścieżki przechodzą `check_rel_path` (bez `..`, `/` na początku, `\`, `:` itd.).
3. Instalacja Minecrafta + loadera ([mc-game-files](../02-minecraft/mc-game-files.md)).
4. `sync::scan` → sha1 plików na dysku (kandydaci: pliki z manifestu, overrides, poprzednie `managedFiles`)
   + lista `mods/*.jar`.
5. `sync::plan` (czysta funkcja) → `download`, `delete`, nowe `managed`. **Nie ma skrótu „ta sama wersja → nic”**:
   plan liczy się zawsze, a dla niezmienionej instancji jest pusty.
6. `sync::apply`: pobranie do `instances/<id>/.staging/` (weryfikacja sha1 + rozmiaru), przeniesienie (`rename`,
   awaryjnie kopia), usunięcia, sprzątnięcie `.staging/`.
7. Zapis kopii manifestu (`instances/<id>/manifest.json`) i `instance.json`. Changelog dla gracza:
   `changes_since` — wpisy nowsze niż `installedVersion` (świeża instalacja: tylko najnowszy).
8. Przerwanie/błąd przed krokiem 7 → `instance.json` wskazuje poprzednią wersję, przy następnym „Graj” plan liczy się
   od nowa. (Pliki przeniesione przed błędem zostają — instancja nie jest w pełni transakcyjna.)

### Reguły planera (`sync::plan`, 7 testów jednostkowych)
- Brane są tylko `Manifest::player_files()` — `files[]` bez `side: "server"`; `serverFiles`/`serverOverrides` nigdy.
- Plik paczki: brak na dysku albo inny sha1 → pobierz (to też naprawia uszkodzone pliki).
- Mod opcjonalny: wybór gracza (`optional` w `instance.json`) > `optional.default` z manifestu; wyłączony → usuń, jeśli jest.
- Plik zarządzany (`kind: file`), którego nie ma już w manifeście → usuń; usunięty override → usuń tylko, jeśli sha1
  na dysku = zapisany (gracz go nie zmienił).
- **F-20**: każdy `mods/*.jar` (bez rozróżniania wielkości liter rozszerzenia) spoza paczki → usuń; inne pliki i
  podfoldery `mods/` (np. configi modów) zostają.
- Overrides: plik brak → pobierz; sha1 = paczka → nic; `always` → nadpisz; `once` → zostaw; `if-unmodified` →
  nadpisz tylko, gdy plik na dysku = sha1 zapisany przy instalacji (zmieniony zostaje, a w `managedFiles` zostaje
  stary sha1, więc „zmieniony” da się dalej wykryć).

### Weryfikacja
- `Verify::Quick` (zwykłe „Graj”): plik `kind: file` z zapisanym rozmiarem = rozmiar na dysku uznany za poprawny
  (bez hashowania); overrides zawsze hashowane.
- `Verify::Full` („Napraw pliki”): sha1 wszystkiego.
- Hashe: launcher używa tylko `sha1` (wymagany w schemacie); `sha512` w manifeście jest opcjonalny i dziś
  nieużywany. sha1 jest wspólny dla Modrinth (`files[].hashes` zawiera `sha1` i `sha512`) i CurseForge
  (`HashAlgo`: `1=Sha1`, `2=Md5`).

### Offline
- Katalog niedostępny → kopia z `<data>/cache/` (znów weryfikowana podpisem i `serial`).
- Manifest niedostępny, a instancja ma `instance.json` i kopię manifestu → gra startuje **tylko** gdy kopia ma ten
  sam `id` i `version` = `installedVersion`; synchronizacja jest wtedy całkowicie pomijana (nic nie jest pobierane ani
  sprawdzane).

### Cache
Wspólny cache modów (`shared/cache/<sha1>`) **nie istnieje** — każda instancja pobiera swoje mody. Istnieje tylko
cache zasobów katalogu (ikony, banery, manifesty) w `<data>/cache/assets/<sha256>` (`packs::fetch_asset`).

### Pomiary (M3, 2026-12-11, dev, Modrinth CDN)
Świeża instalacja paczki (Fabric + 5 modów + 2 configi) 2,1 s przy gotowej grze; aktualizacja 1.1.0 → 1.2.0
(−Lithium, +FerriteCore) 1,6 s; „Graj” bez zmian ok. 1,3 s.

## Wpływ na launcher

- Podział zrealizowany: czysty planer (`sync::plan`) + I/O (`sync::scan`, `sync::apply`).
- Tryb szybki ufa rozmiarowi pliku — podmiana moda na plik tej samej wielkości wykryje dopiero „Napraw pliki”.
- Offline nie sprawdza plików wcale — ewentualne uszkodzenia wyjdą dopiero online.
- Pliki przeniesione przed błędem w `apply` zostają na dysku; kolejny plan to naprawi, ale gra między tymi
  momentami nie powinna startować (dziś błąd przerywa „Graj”).
- Rozbieżność do rozważenia: `packs/mod.rs` opisuje łańcuch „pliki po sha1/sha512”, a faktycznie sprawdzany jest tylko sha1.

## Otwarte pytania

- [x] Aktualizacja automatyczna czy z potwierdzeniem? → **automatycznie przy „Graj” + changelog** ([R-15](../01-project/requirements.md), 2026-12-11); zmiana 2026-12-15 (F-54): przycisk
  „Zaktualizuj” / „Zainstaluj” robi samą synchronizację (`pack_play` z `launch = false`), potem „Graj”.
- [x] Czy gracz może dodawać własne mody? → **nie** ([R-16](../01-project/requirements.md), 2026-12-11). Pliki niezarządzane w `mods/` → **usuwane automatycznie** (F-20, 2026-12-11); w innych folderach (np. `resourcepacks/`, `screenshots/`, `saves/`) zostają.
- [x] Rollback → **nie w MVP**; zawsze najnowsza wersja, admin publikuje poprawkę (ewentualnie `pack-builder rollback` po MVP) (2026-12-11, [ADR-0006](../01-project/decisions/ADR-0006.md)).
- [ ] Czy weryfikować też `sha512`, gdy jest w manifeście (silniejszy hash niż sha1)?
- [ ] Wspólny cache modów między instancjami (hardlink/kopia) — po MVP?
- [ ] Czy tryb offline powinien robić choćby szybką weryfikację (rozmiary) plików?

## Powiązane

- [Manifest paczki](../03-modding/modpack-manifest.md) — wejście synchronizacji.
- [Pliki gry](../02-minecraft/mc-game-files.md) — ten sam wzorzec pobierania i weryfikacji.
- [Modrinth API](../03-modding/modrinth-api.md), [CurseForge API](../03-modding/curseforge-api.md) — źródła plików.
- [Ustawienia instancji](instance-settings.md) — przechowywane obok stanu sync.
