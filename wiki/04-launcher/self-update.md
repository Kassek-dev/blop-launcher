---
id: self-update
title: Samoaktualizacja launchera
category: launcher
status: verified
updated: 2026-12-14
depends_on: []
related: [tech-stack-options, architecture-overview, ci-release, ADR-0008]
sources: [https://v2.tauri.app/plugin/updater/, https://github.com/tauri-apps/plugins-workspace/blob/updater-v2.14.1/plugins/updater/src/config.rs, https://github.com/tauri-apps/plugins-workspace/blob/updater-v2.14.1/plugins/updater/src/updater.rs, https://github.com/tauri-apps/tauri-action/blob/v0.6.2/action.yml, https://github.com/tauri-apps/tauri-action]
---

# Samoaktualizacja launchera

> **TL;DR:** Launcher (Tauri 2) używa `tauri-plugin-updater`: co 6 h pobiera `latest.json` z
> `releases/latest/download/` na GitHubie, ściąga w tle paczkę dla platformy, weryfikuje jej podpis minisign
> (klucz publiczny w konfiguracji) i instaluje przy „Uruchom ponownie” albo przy zamknięciu. Same się aktualizują
> tylko **AppImage** i **NSIS**; `.deb` i buildy dev jedynie informują o nowej wersji.

## Kontekst

Realizuje [R-09](../01-project/requirements.md). Znajomi nie będą ręcznie pobierać nowych wersji —
launcher musi aktualizować się sam, bezpiecznie. Decyzje o kanałach dystrybucji: [ADR-0008](../01-project/decisions/ADR-0008.md).

## Szczegóły

### Mechanizm Tauri 2 (`tauri-plugin-updater`)
Wg [dokumentacji](https://v2.tauri.app/plugin/updater/) i kodu pluginu (wersja 2.14.1, której używamy — `app/Cargo.lock`):

- **Konfiguracja** `plugins.updater` w `tauri.conf.json`: `pubkey` (treść klucza publicznego, nie ścieżka),
  `endpoints` (lista URL; w produkcji wymuszony TLS, chyba że `dangerousInsecureTransportProtocol`),
  `windows.installMode` = `passive` (domyślne) · `basicUi` · `quiet`. W kodzie pluginu są też `allowDowngrades`
  (domyślnie `false`) i `requireSignedVersion` (domyślnie `false`) — tych dwóch nie opisuje strona dokumentacji,
  tylko komentarze w [`config.rs`](https://github.com/tauri-apps/plugins-workspace/blob/updater-v2.14.1/plugins/updater/src/config.rs).
- **`bundle.createUpdaterArtifacts: true`** — `tauri build` tworzy artefakty updatera i pliki `.sig`
  (`"v1Compatible"` tylko dla migracji z v1).
- **Podpis jest obowiązkowy** i nie da się go wyłączyć. Klucz prywatny podawany przez
  `TAURI_SIGNING_PRIVATE_KEY` (treść lub ścieżka) + opcjonalnie `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`;
  pliki `.env` nie są obsługiwane.
- **Podpis obejmuje tylko artefakt**, nie odpowiedź endpointu. Bez `requireSignedVersion` ktoś zdolny podać
  spreparowany `latest.json` mógłby podpiąć starą (ważnie podpisaną) paczkę pod wyższy numer wersji (downgrade).
  `requireSignedVersion: true` sprawdza wersję zapisaną w *trusted comment* podpisu; wydania podpisane CLI,
  które jej nie zapisywało, zostaną odrzucone.
- **Artefakty updatera per platforma**: Linux — tylko **AppImage**; Windows — **NSIS** i MSI; macOS — `.app.tar.gz`.
  `.deb` nie jest aktualizowany przez updater.
- **Statyczny JSON** (`latest.json`): wymagane `version` oraz `platforms.<klucz>.url` i `.signature` (treść
  pliku `.sig`, nie URL); opcjonalne `notes`, `pub_date` (RFC 3339). Klucze `OS-ARCH`, np. `linux-x86_64`,
  `windows-x86_64`. Plugin najpierw szuka klucza `{os}-{arch}-{installer}` (np. `linux-x86_64-appimage`,
  `windows-x86_64-nsis`), potem `{os}-{arch}` ([`updater.rs`](https://github.com/tauri-apps/plugins-workspace/blob/updater-v2.14.1/plugins/updater/src/updater.rs)).
- **Zmienne w URL endpointu**: `{{current_version}}`, `{{target}}` (`linux`/`windows`/`darwin`), `{{arch}}`;
  w kodzie pluginu także `{{bundle_type}}`.
- **API Rust**: `updater().check()` → `Option<Update>`; potem `download_and_install()` albo osobno
  `download()` + `install(bytes)`.
- **Windows**: przy `install` aplikacja kończy się (`std::process::exit(0)`) po uruchomieniu instalatora —
  ograniczenie instalatorów Windows; hook `on_before_exit` pozwala coś zrobić przed wyjściem; instalator
  domyślnie restartuje aplikację (`restart_after_install`, domyślnie `true`).

### Nasza implementacja (stan kodu)
- **Konfiguracja** (`app/src-tauri/tauri.conf.json`): `bundle.targets` = `nsis`, `appimage`, `deb`;
  `createUpdaterArtifacts: true`; NSIS `installMode: currentUser` (per użytkownik, bez admina);
  `plugins.updater.endpoints` = `https://github.com/Kassek-dev/blop-launcher/releases/latest/download/latest.json`,
  `requireSignedVersion: true`, `windows.installMode: passive`, `pubkey` puste w repo — wstrzykiwane w CI.
- **Rodzaj instalacji** (`app/src-tauri/src/updater.rs`, `install_kind`): `Dev` (build debug albo pusty
  `pubkey` → brak sprawdzania), `Nsis` (każdy build release na Windows), `AppImage` (ustawiona zmienna `APPIMAGE`),
  inaczej `System` (`.deb` — tylko informacja o nowej wersji + link do wydań).
- **Przepływ**: `spawn_checks` w `setup` — sprawdzenie przy starcie i co **6 h**; przy znalezieniu emitowane
  zdarzenie `UpdateChanged` (wersja + notatki z `docs/release-notes/<wersja>.md` przez `latest.json`; okno „Co nowego” pokazuje część przed `---`, `app/src/lib/notes.ts`); dla AppImage/NSIS `download()` w tle (weryfikacja
  podpisu przez plugin), wynik trzymany w pamięci (`ready`). Instalacja: komenda `update_restart`
  („Uruchom ponownie”: `install` + `app.restart()`) lub `RunEvent::Exit` w `lib.rs` (najpóźniej przy zamknięciu).
  Błąd sieci = brak aktualizacji (tylko log); nieudane pobieranie → UI proponuje ręczne pobranie.
- Komendy dla UI: `update_info`, `update_check`, `update_restart`.

### Pipeline wydania (`.github/workflows/release.yml`)
- Tag `vX.Y.Z` → job `check` (zgodność wersji, obecność sekretów `TAURI_SIGNING_PRIVATE_KEY`,
  `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`, zmiennej `TAURI_UPDATER_PUBKEY` i in.).
- `build`: `windows-latest` → `nsis`, `ubuntu-22.04` → `appimage,deb`; klucz publiczny zapisywany do
  `src-tauri/tauri.release.json` i przekazany `--config`; `tauri-apps/tauri-action@v0.6.2` z
  `includeUpdaterJson: true` generuje i wgrywa `latest.json` (w nowszych wersjach akcji opcja nazywa się
  `uploadUpdaterJson`) oraz `.sig`. Wydanie powstaje jako **draft** (`releaseDraft: true`) — dopiero ręczna
  publikacja czyni je „latest” dla launcherów.
- `server-assets` dokłada do wydania m.in. `install-launcher.sh`.

### `install-launcher.sh` (Linux, `app/packaging/install-launcher.sh`)
- Instalacja bez roota: AppImage z najnowszego wydania (API GitHuba `releases/latest`, asset `*_amd64.AppImage`,
  weryfikacja `digest` sha256 z API, jeśli jest) → `~/.local/opt/blop-launcher/blop-launcher.AppImage`, dowiązanie
  `~/.local/bin/blop-launcher`, wpis `.desktop` (z obsługą `x-scheme-handler/blop`), ikony wyciągnięte z AppImage.
- Podmiana przez `mv` (działający launcher pracuje dalej); bez FUSE wpis `.desktop` używa `APPIMAGE_EXTRACT_AND_RUN=1`.
- Dalsze aktualizacje robi już updater AppImage; ponowne uruchomienie skryptu naprawia/aktualizuje instalację;
  `--uninstall [--purge]` usuwa (dane gry tylko z `--purge` po potwierdzeniu).
- Tylko x86_64.

### Podpisywanie kodu platformy
- **Windows**: bez certyfikatu code-signing SmartScreen pokazuje ostrzeżenie — opis w treści wydania
  („Więcej informacji” → „Uruchom mimo to”). ⚠️ do weryfikacji: czy podmiana przez updater (tryb `passive`) też
  wywołuje SmartScreen.
- **Linux**: AppImage (auto-update), `.deb` (bez auto-update), skrypt `install-launcher.sh`.

### Kanały
Bez kanałów w MVP (decyzja 2026-12-11); betę realizują pre-release na GitHub (endpoint `releases/latest` ich
nie zwraca). Pipeline: [ci-release](../08-architecture/ci-release.md).

## Wpływ na launcher

- Klucz prywatny updatera tylko w sekretach CI; `pubkey` w repo pusty → lokalne buildy release bez klucza
  działają jako `Dev` (brak sprawdzania), co jest celowe.
- `requireSignedVersion: true` chroni przed downgrade przez spreparowany `latest.json`, ale wymaga, by **wszystkie**
  wydania, z których gracze mogą się aktualizować, były podpisane CLI zapisującym wersję w trusted comment.
- `.deb` nigdy nie dostanie auto-update (plugin go nie obsługuje) — UI musi pokazać link do wydań.
- Na Windows instalacja kończy proces natychmiast — przed `install` trzeba zapisać stan (np. `go_offline` jest
  wołane w `RunEvent::Exit` przed `install_pending`; przy `update_restart` na Windows `install` kończy proces, zanim do niego dojdzie).
- Rozbieżność z [ADR-0008](../01-project/decisions/ADR-0008.md): ADR mówi o wykrywaniu NSIS po „wpisie
  instalatora”, kod uznaje każdy build release na Windows za NSIS (innych paczek Windows nie wydajemy, więc to
  dziś bez skutków).

## Otwarte pytania

- [x] Repo GitHub publiczne czy prywatne? → **publiczne** `Kassek-dev/blop-launcher` (2026-12-11) — release'y pobierane bez tokenu.
- [x] Aktualizacja wymuszona czy opcjonalna? → **pobieranie w tle, instalacja przy restarcie** (pasek „Uruchom ponownie”; najpóźniej przy następnym starcie), 2026-12-11.
- [x] Certyfikat code signing (Windows) → **nie na razie** (2026-12-11); instrukcja instalacji opisze ostrzeżenie SmartScreen. Aktualizacje podpisane kluczem Tauri (minisign).
- [x] Linux → **AppImage (auto-update) + .deb + AUR `blop-launcher-bin`** (te dwa: informacja o nowej wersji), Windows NSIS per-user (2026-12-11, [ADR-0008](../01-project/decisions/ADR-0008.md)).
  Zmiana 2026-12-13: **AUR odrzucony**, zamiast niego skrypt `install-launcher.sh` (AppImage + skrót w menu, aktualizuje się sam jak AppImage).
- [ ] Czy `@tauri-apps/cli` 2.13.0 (używany w CI) zapisuje wersję w trusted comment podpisu? Jeśli nie,
  `requireSignedVersion: true` odrzuci każdą aktualizację — sprawdzić na pierwszym wydaniu testowym. ⚠️ do weryfikacji
- [ ] Czy `update_restart` na Windows powinno wołać `go_offline` przed `install` (proces kończy się w `install`)?
- [ ] Przejście na `uploadUpdaterJson` przy aktualizacji `tauri-action` powyżej v0.6.2.

## Powiązane

- [Opcje technologii](../06-tech/tech-stack-options.md) — od tego zależy mechanizm.
- [Architektura — przegląd](../08-architecture/architecture-overview.md) — GitHub Releases jako komponent systemu.
- [CI/CD i wydania](../08-architecture/ci-release.md) — pipeline budujący i podpisujący wydania.
- [ADR-0008](../01-project/decisions/ADR-0008.md) — kanały dystrybucji i Java.
