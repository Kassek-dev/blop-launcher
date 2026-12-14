---
id: implementation-readiness
title: Gotowość do wdrożenia — luki i spike'i
category: architecture
status: verified
updated: 2026-12-14
depends_on: [architecture-overview, mvp]
related: [app-structure, vps-server, ci-release, drasl-auth-server, mod-loaders, mc-java-runtime, data-flows, deployment, blopctl]
sources: [https://github.com/unmojang/drasl, https://github.com/yushijinhun/authlib-injector, https://v2.tauri.app/plugin/updater/, https://v2.tauri.app/plugin/deep-linking/]
---

# Gotowość do wdrożenia — luki i spike'i

> **TL;DR:** Strona z etapu 8: niewiadome techniczne przypisane do kamieni M0–M6 jako spike'i z kryterium sukcesu i planem B.
> Stan 2026-12-14 (po wydaniu 0.7.0): **S-1, S-3, S-4, S-5, S-6, S-7, S-8 zaliczone**, S-2 zastąpiony innym wdrożeniem (serwer
> za istniejącym proxy TLS), S-9 działa na Linuksie (AppImage, skrypt instalacyjny) — instalatory Windows/.deb bez zapisanego
> testu; S-10 (MC 26.x) otwarty. MVP (M0–M6) wydany jako 0.1.x; strona ma dziś głównie wartość historyczną.

## Kontekst

Etap 8 kończył się listą „czego jeszcze nie wiemy”. Decyzje: [ADR-0006](../01-project/decisions/ADR-0006.md), [ADR-0007](../01-project/decisions/ADR-0007.md),
[ADR-0008](../01-project/decisions/ADR-0008.md); kamienie: [mvp](../07-product/mvp.md). Wyniki pochodzą z wpisów w `CHANGES.md` i `TODO.md`.

## Szczegóły

### Spike'i i weryfikacje (plan z etapu 8)
| # | Niewiadoma | Kamień | Kryterium sukcesu | Plan B |
|---|------------|--------|-------------------|--------|
| S-1 | Drasl 4.x: `POST /drasl/api/v3/users` z kodem bez tokenu admina | M0 | rejestracja w dev-stacku | otwarcie strony `/web/registration?invite=` |
| S-2 | Ingress: tunel przekazuje TCP 80/443, Let's Encrypt HTTP-01 działa | M6 (przed betą) | certyfikat dla `packs.` i `auth.` | `Caddyfile.behind-proxy` lub DNS-01 |
| S-3 | authlib-injector na kliencie 1.21.x (Fabric) i serwerze `itzg` → wejście na serwer kontem Drasl | M0/M2 | gracz z dev-stacku wchodzi na testowy serwer | Loki / argumenty `-Dminecraft.api.*` |
| S-4 | Runtime Java Mojanga: manifest `all.json`, komponenty dla 1.21.x (`java-runtime-delta`) na Win/Linux | M1 | pobrany JRE uruchamia vanilla | Adoptium |
| S-5 | Uruchamianie vanilla 1.21.x z Rusta (argumenty, natives, assety) | M1 | okno gry, wejście do świata | — (krytyczne) |
| S-6 | NeoForge: instalator i processors bez GUI | M4 | instancja NeoForge 1.21.1 startuje | wywołanie oficjalnego instalatora headless |
| S-7 | Tauri updater na AppImage + NSIS (per-user) | M6 | aktualizacja bez interwencji | ręczne pobranie z linku |
| S-8 | keyring na Linux bez Secret Service (np. czysty WM) | M2 | tokeny zachowane po restarcie | plik `0600` |
| S-9 | Deep link `blop://` na Windows (NSIS) i Linux (AppImage/.deb — wpis `.desktop`) | M5 | kliknięcie linku otwiera launcher z kodem | wklejenie kodu ręcznie |
| S-10 | Wersje 26.x MC (nowa numeracja, brak obfuskacji, wymagania Javy) | po MVP | — | MVP celuje w 1.21.x |

### Wyniki spike'ów
| # | Wynik | Data | Dowód |
|---|-------|------|-------|
| S-1 | ✅ **Zaliczony** na Drasl 4.0.2: rejestracja z kodem bez tokenu admina, odrzucenie bez kodu i ponownego użycia kodu, Yggdrasil authenticate/validate/refresh, API login | 2026-12-11 | `server/dev.sh smoke` (w CI, job `server`) |
| S-2 | ⚪ **Zastąpiony**: produkcja stoi tymczasowo na publicznym VPS za istniejącym systemowym Caddy właściciela — tryb `BEHIND_PROXY` (Caddy Blop na zwykłym HTTP, TLS robi zewnętrzny proxy); tunel WireGuard + HTTP-01 w Caddy Blop nie był potrzebny. Do sprawdzenia przy przeprowadzce na VM w domu | 2026-12-12 | `auth.`/`packs.`/`hub.` → 200 z zewnątrz; CI: `caddy validate` w obu trybach i start w trybie proxy |
| S-3 | ✅ **Zaliczony**: serwer itzg Fabric 1.21.4 + authlib-injector 1.2.8; klient przez `blop-core` z kontem Drasl (`-javaagent` + prefetch metadanych) wchodzi Quick Play na `localhost:25565`. Później produkcyjny serwer gry z `blopctl game` (ADR-0012) | 2026-12-11 | `server/dev.sh game`, `--example account -- play --server localhost:25565` |
| S-4 | ✅ **Zaliczony**: Linux — runtime Mojanga `java-runtime-delta` z `all.json` i plan B Adoptium (Temurin 21); Windows — Mojang `javaw.exe` + Adoptium zip | 2026-12-11 | `--example vanilla [-- --adoptium]`, workflow `spike-install` |
| S-5 | ✅ **Zaliczony (Linux)**: vanilla 1.21.4 z Rusta, kod wyjścia 0. Windows: instalacja i komenda ✅ w CI (bez GPU); gra w aplikacji potwierdzona przez właściciela przy M2–M4 (system nie zapisany w `CHANGES.md`) | 2026-12-11 | `spike-install`, testy właściciela |
| S-6 | ✅ **Zaliczony**: własne wykonanie processorów NeoForge 21.1.268 (MC 1.21.1) — Linux do menu; Windows z processorami w 38 s (CI). Rozszerzone o Forge 1.12.2+ w 0.5.0 (1.12.2 / 1.16.5 / 1.20.1 do menu na Linuksie) | 2026-12-11 / 2026-12-13 | `--example pack -- play blop-neo`, `spike-install` |
| S-7 | ✅ **Zaliczony**: lokalnie AppImage 0.1.0 → 0.1.1 (podpis, podmiana pliku przy zamknięciu, `requireSignedVersion`); na wydaniach z GitHuba 0.1.0 → 0.1.1 zadziałało na **Windows (NSIS)** i **AppImage** | 2026-12-11 / 2026-12-12 | log `update: … installing`, test właściciela |
| S-8 | ✅ **Zaliczony (Linux)**: token w Secret Service (KWallet, `keyring` 3, czysty Rust/zbus); bez D-Bus zapis do `<data>/account.token` (0600). Windows Credential Manager — w `CHANGES.md` brak osobnego wpisu z testu ⚠️ do weryfikacji | 2026-12-11 | `--example account` |
| S-9 | 🟡 **Działa na Linuksie**: `tauri-plugin-deep-link` + `single-instance` (feature `deep-link`), `blop://invite/<kod>` (też zimny start). AppImage: rejestracja w runtime (`register_all`) z obejściem `xdg-mime` (0.1.2); `install-launcher.sh` zapisuje `.desktop` ze schematem `blop://` (0.5.0). Instalator NSIS i `.deb` — brak zapisanego testu ⚠️ do weryfikacji | 2026-12-11 / 2026-12-12 / 2026-12-13 | `events::invite_from_url` (test), `lib.rs`, `test-install-launcher.sh` (CI) |
| S-10 | ⚪ **Otwarty** — brak prac nad 26.x | — | — |

Odkrycie przy S-3: Drasl odsyła authlib-injector (nagłówek ALI) na swój `BaseURL`, więc serwer gry musi widzieć `https://auth.<domena>`
z zaufanym certyfikatem — na produkcji spełnione, w dev: aliasy sieci Dockera + truststore z CA Caddy.
Odkrycie przy S-2/M6: rekordy DNS za proxy Cloudflare blokowały GitHub Actions (403) i groziły zablokowaniem sprawdzania sesji
przez serwer gry — `auth.`/`packs.`/`hub.` muszą być „DNS only”.

### Rzeczy do przygotowania przez właściciela
M0–M5 działały w całości lokalnie na `server/compose.dev.yaml`. Stan zadań infrastrukturalnych:

| Zadanie | Stan (2026-12-14) |
|---------|-------------------|
| 🧑 Klucz API CurseForge | nieużywany — `blopctl pack` nie obsługuje jeszcze CurseForge; wszystkie mody z Modrinth |
| 🧑 Subdomeny `auth.`, `packs.`, `hub.` w DNS | ✅ (produkcja, „DNS only”) |
| 🧑 Serwer Blop | ✅ tymczasowo publiczny VPS (aarch64) za systemowym Caddy, instalacja `blopctl setup` (ADR-0011); VM na Proxmoxie w domu — docelowo, otwarte |
| 🧑 Maszyna dla serwera gry z `-javaagent` | ✅ serwer gry `blopctl game` na tym samym VPS (ADR-0012) |

### Ryzyka
| Ryzyko | Wpływ | Mitigacja |
|--------|-------|-----------|
| Awaria serwera Blop | brak aktualizacji, logowania i funkcji huba | gra offline na zainstalowanej wersji; ważne tokeny; `blopctl backup` + timer, `setup --restore` |
| Zmiany API Drasla między wersjami | rejestracja/logowanie/peleryny | przypięta wersja obrazu Drasla; `dev.sh smoke` w CI |
| Mody CF bez dystrybucji | brak moda w paczce | dziś tylko Modrinth; przy CF: kontrola w `blopctl pack` + zamienniki |
| SmartScreen na Windows | nieufność graczy | instrukcja w treści wydania; ewentualny certyfikat później |
| Utrata kluczy (updater, katalog, wydania serwera) | koniec auto-update / zaufania do katalogu | kopie zapasowe u właściciela ([ci-release](ci-release.md)), wiele kluczy katalogu (`keyId`) |

### Plan M0 (pierwsze zadania wdrożenia) — ✅ zrobione 2026-12-11 (historia)
1. ✅ Szkielet monorepo: `app/`, `server/`, `tools/pack-builder/` (usunięty 2026-12-13 — zastąpiony `blopctl pack`), CI.
2. ✅ `server/compose.dev.yaml` + `dev.sh`: Caddy (lokalne CA), Drasl 4.0.2, serwer MC Fabric 1.21.4 z authlib-injector.
3. ✅ pack-builder (TS): `keygen`, `init`, `add`, `remove`, `update`, `release`, `verify` — dziś te same komendy w `blopctl pack`.
4. ✅ S-1, S-3, S-4, S-5, S-6, S-8 (Linux).

Kolejne kamienie (M1–M6) zrealizowane; wydania 0.1.0 → 0.7.0 — przebieg w `CHANGES.md`, stan w `TODO.md`.

## Wpływ na launcher

- Spike'i krytyczne dla MVP są zamknięte; otwarte punkty dotyczą tylko testów na Windows/.deb i przyszłych wersji MC.
- Przed wsparciem MC 26.x (S-10) potrzebny osobny spike: format version JSON, wymagana Java, loadery.

## Otwarte pytania

- [x] Wynik spike'ów S-1…S-9 → tabela „Wyniki spike'ów” (stan 2026-12-14).
- [ ] S-9 na Windows (NSIS) i z `.deb`: czy kliknięcie `blop://invite/…` otwiera zainstalowany launcher? (test ręczny 🧑)
- [ ] S-8 na Windows: czy token trafia do Credential Managera i przetrwa restart? (test ręczny 🧑)
- [ ] S-10: kiedy celować w MC 26.x (nowa numeracja, Java) — po 1.0.0?
- [ ] S-2: przy przeprowadzce na VM w domu — tunel WireGuard + certyfikaty, czy zostać przy wzorcu „za istniejącym proxy”?

## Powiązane

- [Architektura](architecture-overview.md), [Przepływy](data-flows.md), [Struktura aplikacji](app-structure.md).
- [Serwer VPS](vps-server.md), [Wdrożenie](deployment.md), [blopctl](blopctl.md), [CI/CD](ci-release.md), [MVP](../07-product/mvp.md).
- [Drasl](../02-minecraft/drasl-auth-server.md), [Loadery](../03-modding/mod-loaders.md), [Java](../02-minecraft/mc-java-runtime.md).
