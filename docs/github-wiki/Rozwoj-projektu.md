# Rozwój projektu

Kod jest w jednym repozytorium:

| Folder | Co jest w środku |
|--------|------------------|
| `app/` | launcher: Tauri 2 + Svelte 5 (UI) + Rust; logika w crate `app/crates/blop-core` |
| `server/blopctl/` | program serwera `blopctl` (Rust): instalacja, paczki, serwery gry, kopie |
| `server/hub/` | blop-hub (TypeScript, Node 24): znajomi, obecność, zgłoszenia awarii |
| `server/` | docker compose (Caddy, Drasl, hub), lokalny serwer `dev.sh` |
| `schemas/` | JSON Schema kontraktu serwer → launcher (katalog, manifest, podpis, `pack.toml`) |
| `wiki/` | dokumentacja techniczna i decyzje (ADR) — po polsku |
| `docs/github-wiki/` | źródło tej wiki |

Zasady pracy: [`CLAUDE.md`](https://github.com/Kassek-dev/blop-launcher/blob/main/CLAUDE.md), postęp:
[`TODO.md`](https://github.com/Kassek-dev/blop-launcher/blob/main/TODO.md), dziennik:
[`CHANGES.md`](https://github.com/Kassek-dev/blop-launcher/blob/main/CHANGES.md).

## Wymagania

Rust (stable), Node 24, Docker z compose, Python 3; na Linuksie zależności Tauri (webkit2gtk-4.1 itd.).

## Lokalny serwer (bez prawdziwej infrastruktury)

```bash
cd server
./dev.sh up            # Caddy + Drasl + hub na https://auth.localhost, packs.localhost, hub.localhost
./dev.sh seed          # konto admina + zaproszenie (data/dev-seed.json)
./dev.sh pack keygen   # klucz katalogu (blopctl pack na server/data/)
./dev.sh pack init demo && ./dev.sh pack add demo modrinth:sodium && ./dev.sh pack release demo
./dev.sh game          # testowy serwer Minecraft (localhost:25565)
./dev.sh invite        # nowy link zaproszenia
./dev.sh smoke         # test end-to-end
./dev.sh down          # stop; ./dev.sh reset — także dane
```

## Launcher

```bash
cd app
npm ci
npm run tauri dev      # build deweloperski: katalog https://packs.localhost, klucz z server/data/secrets
```

## Testy

```bash
cargo test -p blop-core                     # w app/
npm test && npm run check                   # w app/ (vitest, svelte-check)
cargo test                                  # w server/blopctl/
npm test                                    # w server/hub/
python3 tools/wiki.py check                 # dokumentacja
python3 tools/schemas.py check              # schematy i przykłady
python3 tools/gh_wiki.py gen --check        # ta wiki: strona Komendy-blopctl aktualna
```

Podgląd interfejsu bez serwera i konta: `python3 server/scripts/panel-local.py` (panel www) i `tools/ui-check/launcher.js`
(launcher na danych przykładowych, przez Playwright; opis w nagłówku pliku).

CI (`.github/workflows/ci.yml`) uruchamia to samo, a dodatkowo instaluje `blopctl` na czystym runnerze
(paczki, ogłoszenia, serwer gry, kopie) i sprawdza skrypt instalacyjny launchera.

## Wydania

Jedna wersja dla launchera i serwera. `python3 tools/bump_version.py X.Y.Z`, tag `vX.Y.Z` → workflow
`release.yml` buduje szkic wydania (instalator Windows, AppImage, `.deb`, `latest.json` dla aktualizacji, `blopctl`
x86_64/aarch64, `install.sh`, `install-launcher.sh`, obraz `blop-hub`); publikacja szkicu ręcznie.

Zmienne i sekrety GitHub (Settings → Secrets and variables → Actions):

| Nazwa | Rodzaj | Do czego |
|-------|--------|----------|
| `BLOP_CATALOG_URL` | zmienna | `https://packs.<domena>/catalog.json` wbudowany w launcher |
| `BLOP_CATALOG_PUBKEYS` | zmienna | klucz(e) publiczne katalogu z `blopctl status` |
| `TAURI_UPDATER_PUBKEY` + `TAURI_SIGNING_PRIVATE_KEY(_PASSWORD)` | zmienna + sekrety | podpis aktualizacji launchera |
| `BLOPCTL_RELEASE_PUBKEY` + `BLOPCTL_SIGNING_KEY` | zmienna + sekret | podpis wydań `blopctl` |

Szczegóły: [`wiki/08-architecture/ci-release.md`](https://github.com/Kassek-dev/blop-launcher/blob/main/wiki/08-architecture/ci-release.md).

## Ta wiki

Strony są w `docs/github-wiki/`; `Komendy-blopctl.md` generuje `python3 tools/gh_wiki.py gen` z pomocy `blopctl`.
Publikacja: `python3 tools/gh_wiki.py publish`.
