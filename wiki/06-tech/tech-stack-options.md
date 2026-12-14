---
id: tech-stack-options
title: Opcje stosu technologicznego
category: tech
status: verified
updated: 2026-12-14
depends_on: [requirements]
related: [ADR-0002, ADR-0004, self-update, launcher-references, architecture-overview, design-system]
sources: [https://v2.tauri.app/plugin/updater/, https://v2.tauri.app/learn/window-customization/, https://svelte.dev/docs/svelte/overview]
---

# Opcje stosu technologicznego

> **TL;DR:** Porównanie z etapu 4: **Tauri 2 (Rust + web UI)**, **Electron (Node + web UI)**, .NET/Avalonia,
> Kotlin/Compose. Wybrano **Tauri 2 + Svelte 5/TypeScript + rdzeń w Rust** ([ADR-0002](../01-project/decisions/ADR-0002.md),
> [ADR-0004](../01-project/decisions/ADR-0004.md)); poniżej też faktyczny stos wydania 0.7.0 (launcher i serwer).

## Kontekst

Etap 4. Wybór wpływa na: self-update ([self-update](../04-launcher/self-update.md)), dostępne biblioteki
([launcher-references](../04-launcher/launcher-references.md)), rozmiar instalatora, styl UI i nasze kompetencje.

## Szczegóły

### Porównanie (etap 4, wartości orientacyjne ⚠️ z pamięci modelu, nie mierzone)
| Kryterium | Tauri 2 | Electron | .NET 8+/Avalonia | Kotlin + Compose Desktop |
|-----------|---------|----------|------------------|--------------------------|
| Rozmiar instalatora | ~10–20 MB | ~80–150 MB | ~30–70 MB | ~50–100 MB (z JRE) |
| UI | HTML/CSS/JS (dowolny framework) | HTML/CSS/JS | XAML | Compose |
| Logika natywna | Rust | Node.js | C# | Kotlin/JVM |
| Self-update | wbudowany plugin + GitHub | electron-updater + GitHub | Velopack | własny / Conveyor |
| Gotowe biblioteki MC | wzorzec: Modrinth App (GPL) | `@xmcl/*` (MIT) | niewiele | ekosystem JVM (HMCL — GPL) |
| Webview | systemowy (różnice między OS, WebKitGTK na Linux) | Chromium wbudowany (spójny) | — | — |
| Pamięć w tle | niska | wyższa | średnia | średnia |

### Decyzja
**Wybrano Tauri 2 + TypeScript + Rust** — [ADR-0002](../01-project/decisions/ADR-0002.md) (2026-12-11).

### Wstępna rekomendacja (historyczna)
**Tauri 2 + TypeScript (React/Svelte/Vue) + Rust core** — lekkość, nowoczesny UI, sprawdzony wzorzec (Modrinth App),
dobry updater. Jeśli priorytetem jest szybkość implementacji i znajomość JS — **Electron + `@xmcl`**.

### Narzędzie admina / VPS
Plan z etapu 4: prosty CLI (TypeScript/Node, Python lub Rust) do budowania manifestów + statyczny hosting (nginx/Caddy).
Realizacja: pack-builder w TS (MVP) → od 0.2.0 program `blopctl` w Rust, od 0.5.0 także `blopctl pack`/`announce`
natywnie w Rust (pack-builder TS usunięty) — [ADR-0011](../01-project/decisions/ADR-0011.md). Zob.
[architecture-overview](../08-architecture/architecture-overview.md).

### Stos w wydaniu 0.7.0 (stan repozytorium 2026-12-14)
| Warstwa | Technologia | Uwagi |
|---------|-------------|-------|
| Okno / powłoka | **Tauri 2** (`tauri` 2.13, `tray-icon`) | wtyczki: `updater`, `deep-link` + `single-instance`, `notification`, `dialog`, `opener`; okno bez dekoracji systemowych |
| UI | **Svelte 5** + TypeScript + Vite | testy `vitest`, `svelte-check`; fonty z `@fontsource-variable/*`; bez biblioteki komponentów |
| Kontrakt UI ↔ Rust | `tauri-specta` / `specta` (wersje rc) | generuje `app/src/lib/api/bindings.ts` |
| Rdzeń | crate **`blop-core`** (Rust) | `tokio`, `reqwest` 0.13 + `rustls` (ring), `sha1`/`sha2`/`md-5`, `ed25519-dalek` (podpis katalogu), `zip`, `flate2`/`tar`, `keyring` 3 (tokeny, funkcja `client`) |
| Aktualizacje | `tauri-plugin-updater` | podpis aktualizacji obowiązkowy; NSIS i AppImage, `.deb` bez auto-update — [ADR-0008](../01-project/decisions/ADR-0008.md) |
| Serwer — hub | **blop-hub**: Node ≥ 24, TypeScript uruchamiany wprost, bez zależności runtime | [ADR-0009](../01-project/decisions/ADR-0009.md) |
| Serwer — admin | **`blopctl`** (Rust): `clap`, `inquire`, `reqwest` (blocking), `toml`, `jsonschema`; korzysta z `blop-core` bez funkcji `client`; binarki musl x86_64/aarch64 | [ADR-0011](../01-project/decisions/ADR-0011.md) |
| Serwer — usługi | Caddy (TLS), Drasl (konta), serwer gry `itzg/minecraft-server` + authlib-injector, docker compose | [ADR-0007](../01-project/decisions/ADR-0007.md), [ADR-0012](../01-project/decisions/ADR-0012.md) |

## Wpływ na launcher

- Decyzja: [ADR-0002](../01-project/decisions/ADR-0002.md) (Tauri 2 + TS + Rust), [ADR-0004](../01-project/decisions/ADR-0004.md) (Svelte 5).
- Rust okazał się konieczny także po stronie serwera (`blopctl`) — wspólny kod z launcherem (`blop-core`: format paczek, Modrinth, `.mrpack`, configi udostępnień).
- Na Linuksie UI działa w WebKitGTK; CI testuje rdzeń na Linux + Windows (job `core`), UI tylko na Linuksie (job `app`) — renderowanie sprawdzane ręcznie.
- Design system musi dać się przenieść do wybranego UI ([design-system](../05-design/design-system.md)).

## Otwarte pytania

- [x] W jakich językach właściciel czuje się najpewniej? → **TypeScript / JS (web)** (2026-12-11). Rust/C#/Java — nie.
  Konsekwencja: Electron pozwala pisać całość (UI + logika) w TS; Tauri wymaga rdzenia w Rust (lub logiki w TS z ograniczonym dostępem do systemu / sidecar Node).
- [x] Docelowe systemy? → **Windows + Linux** (2026-12-11). Dla Tauri na Linux: WebKitGTK — różnice renderowania do przetestowania.
- [x] Priorytet / stos? → Tauri 2 + TS + Rust ([ADR-0002](../01-project/decisions/ADR-0002.md), 2026-12-11).
- [x] Framework UI → **Svelte 5** ([ADR-0004](../01-project/decisions/ADR-0004.md), 2026-12-11).
- [ ] Lista bibliotek Rust/TS z uzasadnieniem (TODO etap 4) — tabela wyżej opisuje stan, ale bez porównania alternatyw.
- [ ] `specta`/`tauri-specta` przypięte do wersji `rc` — kiedy przejść na stabilne?

## Powiązane

- [Wymagania](../01-project/requirements.md) — kryteria wyboru.
- [Self-update](../04-launcher/self-update.md) — zależy od stosu.
- [Launchery — referencje](../04-launcher/launcher-references.md) — biblioteki do wykorzystania.
- [Architektura](../08-architecture/architecture-overview.md) — konsekwencje wyboru.
- [Design system](../05-design/design-system.md) — implementacja tokenów.
