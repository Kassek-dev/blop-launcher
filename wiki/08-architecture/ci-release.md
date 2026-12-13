---
id: ci-release
title: CI/CD i wydania
category: architecture
status: draft
updated: 2026-12-13
depends_on: [ADR-0007, ADR-0008]
related: [self-update, app-structure, pack-builder, implementation-readiness]
sources: []
---

# CI/CD i wydania

> **TL;DR:** GitHub Actions: `ci.yml` (testy i lint na każdy push/PR, filtr po ścieżkach) oraz `release.yml` (tag `v*` →
> NSIS, AppImage, .deb, podpisy updatera, `latest.json`, szkic release → publikacja; skrypt instalacyjny dla Linuksa). Sekrety tylko w GitHub Secrets.

## Kontekst

Monorepo ([ADR-0007](../01-project/decisions/ADR-0007.md)), formaty i self-update ([ADR-0008](../01-project/decisions/ADR-0008.md)),
brak certyfikatu podpisu Windows (SmartScreen — opisany w instrukcji instalacji).

## Szczegóły

### `ci.yml` (push, pull_request)
| Job | Gdy zmiana w | Kroki |
|-----|--------------|-------|
| `docs` | `wiki/**`, `schemas/**`, `tools/*.py` | `python3 tools/wiki.py check`, `python3 tools/schemas.py check` |
| `core` | `app/crates/**`, `schemas/**` | `cargo fmt --check`, `cargo clippy -D warnings`, `cargo test -p blop-core` (Linux + Windows) |
| `ui` | `app/src/**`, `app/package.json` | `npm ci`, `svelte-check`, `vitest`, `eslint` |
| `app-build` | `app/**` | `tauri build --debug` na ubuntu-22.04 (zależności webkit2gtk-4.1) — test kompilacji |
| `server` | `server/**` | `docker compose config`, `caddy validate`, smoke test dev-stacku z wydaniem paczki przez `./dev.sh pack` |
| `blopctl` | `server/**`, `schemas/**` | fmt, clippy, testy, instalacja na runnerze: paczki, ogłoszenia, serwer gry, kopie (job `pack-builder` w TS usunięty 2026-12-13) |

Stan (M0, 2026-12-11): `.github/workflows/ci.yml` zaimplementowany (filtr ścieżek `dorny/paths-filter`); job `ui` i `app-build`
połączone w jeden `app` (npm ci → svelte-check → vitest → vite build → clippy workspace → bindings → `tauri build --debug --no-bundle`);
`docs` sprawdza też `tools/design_tokens.py --check`; `server` uruchamia dev-stack i `dev.sh smoke`. `release.yml` — zaimplementowany w M6 (2026-12-11), jeszcze nieuruchomiony (czeka na klucze i infrastrukturę).

### `release.yml` (tag `v*.*.*`)
1. Sprawdzenie zgodności wersji (jedna wersja launchera i serwera, ADR-0011): tag = `tauri.conf.json` = `Cargo.toml` (+ `Cargo.lock`) = `package.json` (+ lock) = `server/blopctl/Cargo.toml` (+ lock) — `python3 tools/bump_version.py X.Y.Z` ustawia, `--check vX.Y.Z` sprawdza;
   oraz obecności konfiguracji (sekret klucza updatera, zmienne `TAURI_UPDATER_PUBKEY`, `BLOP_CATALOG_URL` — https i nie `localhost`, `BLOP_CATALOG_PUBKEYS`, `BLOPCTL_SIGNING_KEY` + `BLOPCTL_RELEASE_PUBKEY` — i że klucz publiczny pasuje do sekretu).
2. Macierz `tauri-apps/tauri-action`:
   - `windows-latest` → NSIS `.exe` + `.nsis.zip.sig`,
   - `ubuntu-22.04` → `.AppImage` + `.AppImage.sig`, `.deb`.
   Env: `TAURI_SIGNING_PRIVATE_KEY`, `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`; build-time: `BLOP_CATALOG_URL`, publiczne klucze katalogu.
3. `latest.json` (updater) dołączony do release; release jako **draft** → ręczna publikacja. Updater czyta
   `releases/latest/download/latest.json`, a GitHub nie traktuje pre-release jako „latest” — dlatego beta = zwykłe wydania `0.x`
   (pre-release tylko dla wersji, których gracze nie mają dostać). Klucz publiczny updatera trafia do buildu przez
   `--config src-tauri/tauri.release.json` (generowany w jobie ze zmiennej); w repo `pubkey` jest pusty → buildy lokalne bez auto-update.
4. ~~`aur`~~ — odrzucone 2026-12-13 (ADR-0008); job `server-assets` dołącza do wydania `install-launcher.sh` dla graczy na Linuksie.
5. Serwer ([blopctl](blopctl.md)): job `blopctl` — statyczna binarka musl na `ubuntu-24.04` (x86_64) i `ubuntu-24.04-arm` (aarch64)
   z `BLOPCTL_RELEASE_PUBKEY` wkompilowanym; job `images` — `ghcr.io/kassek-dev/blop-hub` (amd64 + arm64; `blop-pack-builder` tylko do 0.4.x,
   tag = wersja bez `v`); job `server-assets` (po `build`, gdy szkic wydania już istnieje) — `SHA256SUMS` + `SHA256SUMS.sig`
   (`tools/release_sign.mjs sign`) i `install.sh` do wydania.

### Sekrety
| Sekret | Gdzie | Uwagi |
|--------|-------|-------|
| `TAURI_SIGNING_PRIVATE_KEY(_PASSWORD)` | GitHub Secrets (ustawione 2026-12-11) | podpis aktualizacji (minisign); oryginał + hasło u właściciela w `~/.tauri/blop-updater.*` (0600) — **kopia zapasowa obowiązkowa**: utrata = koniec auto-update dla zainstalowanych launcherów |
| `TAURI_UPDATER_PUBKEY` | GitHub Variables (ustawione 2026-12-11) | klucz publiczny, wstrzykiwany do buildu przez `tauri.release.json` |
| `AUR_SSH_PRIVATE_KEY` | GitHub Secrets | M6 |
| `catalog-signing.key` | **tylko serwer** (`server/data/secrets/`) | nigdy w CI; publiczny klucz + `keyId` w kodzie launchera |
| `CURSEFORGE_API_KEY` | tylko serwer | pack-builder |
| `BLOPCTL_SIGNING_KEY` | GitHub Secrets (ustawione 2026-12-12; oryginał `~/.tauri/blopctl-release.key` u właściciela, 0600) | podpis `SHA256SUMS` wydań serwera (base64 ziarna Ed25519 z `node tools/release_sign.mjs keygen`); kopia zapasowa u właściciela — utrata = nowy klucz i ręczna reinstalacja `blopctl` na serwerach |
| `BLOPCTL_RELEASE_PUBKEY` | GitHub Variables | klucz publiczny wkompilowany w `blopctl` (`self-verify`, `update`) |

### Wersjonowanie
SemVer; `0.x` do bety, `1.0.0` po kryteriach z [mvp](../07-product/mvp.md). Changelog launchera w treści GitHub Release (sekcje: Nowe, Poprawki).

## Wpływ na launcher

- Updater wbudowany tylko w buildy z tagu (dev bez auto-update).
- Wersja i kanał widoczne w Ustawieniach (V-07) i na ekranie powitalnym.

## Otwarte pytania

- [ ] Czy budować też Windows ARM64 / Linux ARM64 (raczej nie — brak graczy z ARM)?

## Powiązane

- [deployment](deployment.md) — skąd wydanie bierze adresy i klucze, wdrożenie serwera, kopie zapasowe

- [Self-update](../04-launcher/self-update.md), [Struktura aplikacji](app-structure.md), [pack-builder](pack-builder.md).
- [Gotowość do wdrożenia](implementation-readiness.md).
