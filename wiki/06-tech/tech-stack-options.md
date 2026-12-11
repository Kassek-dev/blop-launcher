---
id: tech-stack-options
title: Opcje stosu technologicznego
category: tech
status: draft
updated: 2026-12-11
depends_on: [requirements]
related: [ADR-0002, ADR-0004, self-update, launcher-references, architecture-overview, design-system]
sources: []
---

# Opcje stosu technologicznego

> **TL;DR:** Główni kandydaci: **Tauri 2 (Rust + web UI)** i **Electron (Node + web UI)**; alternatywy:
> .NET/Avalonia, Kotlin/Compose. Decyzja w etapie 4 jako ADR, po odpowiedziach na pytania poniżej.

## Kontekst

Etap 4. Wybór wpływa na: self-update ([self-update](../04-launcher/self-update.md)), dostępne biblioteki
([launcher-references](../04-launcher/launcher-references.md)), rozmiar instalatora, styl UI i nasze kompetencje.

## Szczegóły

### Porównanie (wstępne)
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
Niezależnie od launchera: prosty CLI (TypeScript/Node, Python lub Rust) do budowania manifestów + statyczny
hosting (nginx/Caddy). Zob. [architecture-overview](../08-architecture/architecture-overview.md).

## Wpływ na launcher

- Decyzja: [ADR-0002](../01-project/decisions/ADR-0002.md).
- Design system musi dać się przenieść do wybranego UI ([design-system](../05-design/design-system.md)).

## Otwarte pytania

- [x] W jakich językach właściciel czuje się najpewniej? → **TypeScript / JS (web)** (2026-12-11). Rust/C#/Java — nie.
  Konsekwencja: Electron pozwala pisać całość (UI + logika) w TS; Tauri wymaga rdzenia w Rust (lub logiki w TS z ograniczonym dostępem do systemu / sidecar Node).
- [x] Docelowe systemy? → **Windows + Linux** (2026-12-11). Dla Tauri na Linux: WebKitGTK — różnice renderowania do przetestowania.
- [x] Priorytet / stos? → Tauri 2 + TS + Rust ([ADR-0002](../01-project/decisions/ADR-0002.md), 2026-12-11).
- [x] Framework UI → **Svelte 5** ([ADR-0004](../01-project/decisions/ADR-0004.md), 2026-12-11).

## Powiązane

- [Wymagania](../01-project/requirements.md) — kryteria wyboru.
- [Self-update](../04-launcher/self-update.md) — zależy od stosu.
- [Launchery — referencje](../04-launcher/launcher-references.md) — biblioteki do wykorzystania.
- [Architektura](../08-architecture/architecture-overview.md) — konsekwencje wyboru.
- [Design system](../05-design/design-system.md) — implementacja tokenów.
