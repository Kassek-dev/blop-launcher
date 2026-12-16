---
id: ci-release
title: CI/CD i wydania
category: architecture
status: verified
updated: 2026-12-14
depends_on: [ADR-0007, ADR-0008]
related: [self-update, app-structure, pack-builder, implementation-readiness, blopctl, deployment, ADR-0011]
sources: [https://github.com/tauri-apps/tauri-action, https://raw.githubusercontent.com/tauri-apps/tauri-action/v0.6.2/action.yml, https://github.com/dorny/paths-filter, https://v2.tauri.app/plugin/updater/, https://docs.github.com/en/rest/releases/releases#get-the-latest-release, https://docs.github.com/en/repositories/releasing-projects-on-github/linking-to-releases]
---

# CI/CD i wydania

> **TL;DR:** GitHub Actions: `ci.yml` (testy i lint na push do `main` i PR, filtr po ścieżkach), `release.yml` (tag `v*` →
> kontrola wersji i konfiguracji → NSIS, AppImage, .deb z podpisami updatera i `latest.json`, statyczne `blopctl` x86_64/aarch64,
> obraz `blop-hub` w GHCR, `SHA256SUMS` + podpis, `install.sh`, `install-launcher.sh` → **szkic** wydania → ręczna publikacja)
> oraz ręczny `spike-install.yml`. Jedna wersja launchera i serwera (`tools/bump_version.py`). Sekrety tylko w GitHub Secrets.

## Kontekst

Monorepo ([ADR-0007](../01-project/decisions/ADR-0007.md)), formaty i self-update ([ADR-0008](../01-project/decisions/ADR-0008.md)),
jedna wersja launchera i serwera ([ADR-0011](../01-project/decisions/ADR-0011.md)), brak certyfikatu podpisu Windows (SmartScreen —
opisany w treści wydania).

## Szczegóły

### `ci.yml` (push do `main`, pull_request)
Job `changes` (`dorny/paths-filter@v3`) wystawia wyjścia `'true'`/`'false'` dla filtrów; reszta jobów ma `if:` na swoim filtrze. Przebiegi na push do `main` nie anulują się nawzajem (grupa `concurrency` z `sha`): filtr porównuje tylko z poprzednim pushem, więc anulowany przebieg zostawiłby kod bez testów; anulowane są tylko starsze przebiegi PR. Ręczne uruchomienie (`gh workflow run ci.yml`) puszcza wszystkie joby bez filtra.
`concurrency` przerywa starsze przebiegi tej samej gałęzi.

| Job | Filtr (zmiany w) | Kroki |
|-----|------------------|-------|
| `docs` | `wiki/**`, `schemas/**`, `tools/*.py`, `CLAUDE.md` | `wiki.py check`, `schemas.py check`, `design_tokens.py --check` |
| `core` | `app/crates/**`, `app/Cargo.*`, `schemas/**` | Linux + Windows: `cargo fmt --all --check`, `clippy -p blop-core -D warnings`, `cargo test -p blop-core` |
| `app` | `app/**`, `wiki/05-design/design-tokens.json` | ubuntu-22.04 (webkit2gtk-4.1): `npm ci`, `npm run check` (svelte-check), `npm test` (vitest), `npm run build`, `clippy --workspace`, `cargo test -p blop-launcher` (regeneruje bindings), `git diff --exit-code bindings.ts`, `tauri build --debug --no-bundle` |
| `installer` | `app/packaging/**` | `shellcheck`, `test-install-launcher.sh` (instalacja/aktualizacja/odinstalowanie z atrapą AppImage) |
| `server` | `server/**`, `schemas/**` | hub: `npm ci`, typecheck, testy; `docker compose config` (prod, dev+game), `caddy validate` (tryb bezpośredni i za proxy); dev-stack: `dev.sh up/seed`, `dev.sh pack keygen/init/release`, `announce add`, `pack verify`, `dev.sh smoke`; próba produkcji `rehearsal.sh` (backup → wipe → restore, status) i tryb `BEHIND_PROXY` przez `prod.sh` |
| `blopctl` | `server/**`, `app/crates/blop-core/**`, `tools/release_sign.mjs`, `tools/gh_wiki.py`, `docs/github-wiki/**`, `schemas/**`, `ci.yml` | fmt, clippy, testy (`--locked`); `gh_wiki.py gen --check`; build z jednorazowym kluczem wydań, obraz huba lokalnie; `install.sh` → `setup` jako root z systemd i Dockerem; komendy (zaproszenia, konta, paczki, ogłoszenia), serwer gry (ADR-0012), backup → `uninstall --purge` → `setup --restore` |

Historia: w M0 (2026-12-11) planowane osobno `ui` i `app-build` zostały połączone w `app`; job `pack-builder` (TS) usunięty
2026-12-13 razem z `tools/pack-builder/`.

### `release.yml` (tag `v[0-9]+.[0-9]+.[0-9]+*` albo `workflow_dispatch` z istniejącym tagiem)
1. **`check`**:
   - `python3 tools/bump_version.py --check vX.Y.Z` — tag = `app/Cargo.toml` (`workspace.package`) = `Cargo.lock`
     (`blop-core`, `blop-launcher`) = `package.json` = `package-lock.json` = `tauri.conf.json` = `server/blopctl/Cargo.toml`
     (+ `Cargo.lock`: `blopctl`, `blop-core`). `bump_version.py X.Y.Z` ustawia wszystko, `--show` wypisuje.
     (`server/hub/package.json` nie jest wersjonowany — obraz huba dostaje tag z wersji wydania.)
   - obecność konfiguracji: `TAURI_SIGNING_PRIVATE_KEY`, `TAURI_UPDATER_PUBKEY`, `BLOP_CATALOG_PUBKEYS`, `BLOP_CATALOG_URL`
     (https i nie `localhost`), `BLOPCTL_SIGNING_KEY` + `BLOPCTL_RELEASE_PUBKEY` (klucz publiczny musi pasować do sekretu);
   - pobranie katalogu spod `BLOP_CATALOG_URL` i weryfikacja jego podpisu kluczami `BLOP_CATALOG_PUBKEYS` (zła domena lub klucz
     zatrzymują wydanie przed budowaniem).
2. **`build`** — `tauri-apps/tauri-action` v0.6.2 (przypięty SHA), macierz:
   - `windows-latest` → `--bundles nsis`,
   - `ubuntu-22.04` → `--bundles appimage,deb`.
   Env: `TAURI_SIGNING_PRIVATE_KEY(_PASSWORD)`, `BLOP_CATALOG_URL`, `BLOP_CATALOG_PUBKEYS`. Klucz publiczny updatera trafia do
   buildu przez `--config src-tauri/tauri.release.json` (generowany w jobie ze zmiennej); w repo `plugins.updater.pubkey` jest
   pusty → buildy lokalne bez auto-update. `releaseDraft: true`, `prerelease: false`, `includeUpdaterJson: true` (`latest.json`),
   treść wydania z `docs/release-notes/<wersja>.md` + instrukcja instalacji (`tools/release_notes.py`); ten sam tekst trafia do
   `latest.json`, więc launcher pokazuje go graczom. Brak pliku zatrzymuje wydanie w `check`.
3. **`blopctl`** — statyczna binarka musl na `ubuntu-24.04` (x86_64) i `ubuntu-24.04-arm` (aarch64) z wkompilowanym
   `BLOPCTL_RELEASE_PUBKEY`.
4. **`images`** — `ghcr.io/kassek-dev/blop-hub:<wersja bez v>` (amd64 + arm64). Obraz `blop-pack-builder` był budowany tylko do 0.4.x.
5. **`server-assets`** (po `build`, `blopctl`, `images` — szkic już istnieje) — `SHA256SUMS` (binarki `blopctl` + `install.sh`) +
   `SHA256SUMS.sig` (`tools/release_sign.mjs sign`), `install.sh` i `install-launcher.sh` (poza `SHA256SUMS`) → `gh release upload`.
6. Publikacja szkicu — ręcznie (lub przez Claude na prośbę właściciela). Updater czyta
   `releases/latest/download/latest.json`; „latest” w GitHubie to najnowsze wydanie **nie-draft i nie-prerelease** — dlatego beta
   = zwykłe wydania `0.x`, pre-release tylko dla wersji, których gracze nie mają dostać.
7. ~~`aur`~~ — odrzucone 2026-12-13 ([ADR-0008](../01-project/decisions/ADR-0008.md)); gracze na Linuksie używają `install-launcher.sh`.

### `spike-install.yml` (ręczny, `workflow_dispatch`)
Instalacja Javy (Mojang + Adoptium), vanilla, Fabric, NeoForge i Forge z processorami na Windows i Linuksie (`--no-launch`, runnery
bez GPU) — sprawdzenie spike'ów S-4/S-5/S-6 ([implementation-readiness](implementation-readiness.md)).

### Sekrety i zmienne
| Nazwa | Gdzie | Uwagi |
|-------|-------|-------|
| `TAURI_SIGNING_PRIVATE_KEY(_PASSWORD)` | GitHub Secrets (2026-12-11) | podpis aktualizacji (minisign); oryginał + hasło u właściciela w `~/.tauri/blop-updater.*` (0600) — **kopia zapasowa obowiązkowa**: utrata = koniec auto-update dla zainstalowanych launcherów |
| `TAURI_UPDATER_PUBKEY` | GitHub Variables (2026-12-11) | klucz publiczny, wstrzykiwany przez `tauri.release.json` |
| `BLOP_CATALOG_URL`, `BLOP_CATALOG_PUBKEYS` | GitHub Variables | adres katalogu i klucze publiczne katalogu wkompilowane w launcher (`src-tauri/build.rs`) |
| `BLOPCTL_SIGNING_KEY` | GitHub Secrets (2026-12-12; oryginał `~/.tauri/blopctl-release.key`, 0600) | podpis `SHA256SUMS` wydań serwera (ziarno Ed25519 z `node tools/release_sign.mjs keygen`); utrata = nowy klucz i ręczna reinstalacja `blopctl` |
| `BLOPCTL_RELEASE_PUBKEY` | GitHub Variables | klucz publiczny w `blopctl` (`self-verify`, `update`) |
| ~~`AUR_SSH_PRIVATE_KEY`~~ | — | nieaktualne: AUR odrzucony |
| `catalog-signing.key` | **tylko serwer** (`/var/lib/blop/secrets/`, w dev `server/data/secrets/`) | nigdy w CI |
| `CURSEFORGE_API_KEY` | tylko serwer | nieużywany: `blopctl pack` jeszcze nie obsługuje CurseForge |
| `GITHUB_TOKEN` | automatyczny | `contents: write` (wydanie), `packages: write` (GHCR) |

### Wersjonowanie
SemVer; `0.x` do bety, `1.0.0` po kryteriach z [mvp](../07-product/mvp.md). Jedna wersja dla launchera, `blopctl` i obrazu huba
(ADR-0011). Procedura: `docs/release-notes/X.Y.Z.md` → `python3 tools/bump_version.py X.Y.Z` → commit → tag `vX.Y.Z` → push. Changelog: plik z opisem wydania,
pisany **przed** tagiem (późniejsza zmiana na GitHubie nie trafi do launchera). Ostatnie wydanie: **1.0.4** (2026-12-16).

## Wpływ na launcher

- Updater działa tylko w buildach z tagu (dev: pusty `pubkey`, osobny identyfikator `….dev` i folder danych `blop-launcher-dev`).
- Launcher z wydania zna tylko produkcyjny adres katalogu i klucze — kontrola w `check` chroni przed wydaniem z adresem dev.
- Wersja widoczna w Ustawieniach (V-07).

## Otwarte pytania

- [ ] Czy budować też Windows ARM64 / Linux ARM64 launchera (raczej nie — brak graczy z ARM; `blopctl` i hub już mają aarch64)?
- [ ] Brak automatycznej publikacji szkicu: zostawić ręczną (kontrola przed wydaniem graczom) czy publikować po zielonym `server-assets`?

## Powiązane

- [deployment](deployment.md) — skąd wydanie bierze adresy i klucze, wdrożenie serwera, kopie zapasowe.
- [blopctl](blopctl.md) — binarka serwera z wydań, `install.sh`, `update`.
- [Self-update](../04-launcher/self-update.md), [Struktura aplikacji](app-structure.md), [pack-builder](pack-builder.md).
- [Gotowość do wdrożenia](implementation-readiness.md), [ADR-0011](../01-project/decisions/ADR-0011.md).
