---
id: implementation-readiness
title: Gotowość do wdrożenia — luki i spike'i
category: architecture
status: draft
updated: 2026-12-11
depends_on: [architecture-overview, mvp]
related: [app-structure, vps-server, ci-release, drasl-auth-server, mod-loaders, mc-java-runtime, data-flows]
sources: []
---

# Gotowość do wdrożenia — luki i spike'i

> **TL;DR:** Wszystkie decyzje właściciela potrzebne do MVP są podjęte. Zostały **niewiadome techniczne** —
> każda przypisana do kamienia (M0–M6) jako spike z kryterium sukcesu i planem B. Żadna nie blokuje startu M0.

## Kontekst

Etap 8 kończy się listą „czego jeszcze nie wiemy”. Decyzje: [ADR-0006](../01-project/decisions/ADR-0006.md), [ADR-0007](../01-project/decisions/ADR-0007.md),
[ADR-0008](../01-project/decisions/ADR-0008.md); kamienie: [mvp](../07-product/mvp.md).

## Szczegóły

### Spike'i i weryfikacje
| # | Niewiadoma | Kamień | Kryterium sukcesu | Plan B |
|---|------------|--------|-------------------|--------|
| S-1 | Drasl 4.x: `POST /drasl/api/v3/users` z kodem bez tokenu admina (zweryfikowane na `master`) | M0 | rejestracja curl-em w dev-stacku | otwarcie strony `/web/registration?invite=` |
| S-2 | Ingress: tunel przekazuje TCP 80/443, Let's Encrypt HTTP-01 działa | M0 | certyfikat dla `packs.` i `auth.` | `Caddyfile.behind-proxy` lub DNS-01 |
| S-3 | authlib-injector na kliencie 1.21.x (Fabric) i serwerze `itzg` → wejście na serwer kontem Drasl | M0/M2 | gracz z dev-stacku wchodzi na testowy serwer | Loki / argumenty `-Dminecraft.api.*` |
| S-4 | Runtime Java Mojanga: manifest `all.json`, komponenty dla 1.21.x (`java-runtime-delta`) na Win/Linux | M1 | pobrany JRE uruchamia vanilla | Adoptium |
| S-5 | Uruchamianie vanilla 1.21.x z Rusta (argumenty, natives, assety) | M1 | okno gry, wejście do świata | — (krytyczne) |
| S-6 | NeoForge: instalator i processors bez GUI (uruchomienie `installer.jar --install-client` vs własna implementacja processors) | M4 | instancja NeoForge 1.21.1 startuje | wywołanie oficjalnego instalatora w trybie headless |
| S-7 | Tauri updater na AppImage + NSIS (per-user) | M6 | aktualizacja 0.0.1 → 0.0.2 bez interwencji | ręczne pobranie z linku |
| S-8 | keyring na Linux bez Secret Service (np. czysty WM) | M2 | tokeny zachowane po restarcie | plik `0600` |
| S-9 | Deep link `blop://` na Windows (NSIS) i Linux (AppImage/.deb — wpis `.desktop`) | M5 | kliknięcie linku otwiera launcher z kodem | wklejenie kodu ręcznie |
| S-10 | Wersje 26.x MC (nowa numeracja, brak obfuskacji, wymagania Javy) | po MVP | — | MVP celuje w 1.21.x |

### Rzeczy do przygotowania przez właściciela przed/w trakcie M0
- 🧑 Subdomeny `auth.` i `packs.` w DNS → publiczny punkt wejścia.
- 🧑 VM na Proxmoxie (Debian 13, Docker), przekierowanie 80/443 przez WireGuard.
- 🧑 Klucz API CurseForge (konsola CurseForge for Studios) — do `server/data/secrets/`.
- 🧑 Maszyna dla serwera gry (VM/PC) z możliwością dodania `-javaagent`.

### Ryzyka
| Ryzyko | Wpływ | Mitigacja |
|--------|-------|-----------|
| Domowe łącze / awaria Proxmoxa | brak aktualizacji i logowania | gra offline na zainstalowanej wersji; ważne tokeny; kopie zapasowe |
| Zmiany API Drasla między wersjami | rejestracja/logowanie | przypięta wersja obrazu Drasla; testy kontraktowe w dev-stacku |
| Mody CF bez dystrybucji | brak moda w paczce | `pack-builder check` + zamienniki z Modrinth |
| SmartScreen na Windows | nieufność graczy | instrukcja instalacji; ewentualny certyfikat później |

### Plan M0 (pierwsze zadania wdrożenia)
1. Szkielet monorepo: `app/` (Tauri 2 + Svelte 5 + workspace Cargo z `blop-core`), `server/`, `tools/pack-builder/`, `ci.yml`.
2. `server/compose.dev.yaml`: Caddy (`tls internal`), Drasl (RequireInvite + seed admina i kodu), serwer MC Fabric 1.21.x z authlib-injector.
3. pack-builder: `keygen`, `init`, `add modrinth:…`, `release` dla przykładowego serwera → `public/` w dev-stacku.
4. Spike'i S-1, S-2 (gdy VM gotowa), S-3.

## Wpływ na launcher

- Etap 9 może zacząć się od M0 bez dalszych decyzji właściciela.

## Otwarte pytania

- [ ] Wynik spike'ów S-1…S-9 — aktualizować tę tabelę w trakcie M0–M6.

## Powiązane

- [Architektura](architecture-overview.md), [Przepływy](data-flows.md), [Struktura aplikacji](app-structure.md).
- [Serwer VPS](vps-server.md), [CI/CD](ci-release.md), [MVP](../07-product/mvp.md).
- [Drasl](../02-minecraft/drasl-auth-server.md), [Loadery](../03-modding/mod-loaders.md), [Java](../02-minecraft/mc-java-runtime.md).
