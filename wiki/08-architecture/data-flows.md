---
id: data-flows
title: Przepływy danych
category: architecture
status: draft
updated: 2026-12-11
depends_on: [architecture-overview, ADR-0006, ADR-0008]
related: [mod-sync, mc-launch-process, drasl-auth-server, pack-builder, self-update, views]
sources: []
---

# Przepływy danych

> **TL;DR:** Pięć kluczowych przepływów: zaproszenie i rejestracja, logowanie, „GRAJ” (katalog → sync → uruchomienie),
> publikacja serwera przez admina i aktualizacja launchera. Każdy z nich ma określone źródło prawdy i zachowanie przy błędzie.

## Kontekst

Łączy decyzje z [ADR-0006](../01-project/decisions/ADR-0006.md) (format, podpis), [ADR-0007](../01-project/decisions/ADR-0007.md) (serwer)
i [ADR-0008](../01-project/decisions/ADR-0008.md) (konta, dystrybucja) z widokami z [views](../07-product/views.md).

## Szczegóły

### 1. Zaproszenie i rejestracja (V-01)
```mermaid
sequenceDiagram
  actor A as Admin
  participant D as Drasl
  actor N as Nowy gracz
  participant L as Launcher
  A->>D: utwórz zaproszenie (www lub API /invites)
  A-->>N: link blop://invite/KOD + link do pobrania
  N->>L: instaluje i otwiera link (deep link → pole kodu)
  L->>D: POST /drasl/api/v3/users {username, password, inviteCode, requestApiToken}
  D-->>L: user + apiToken (kod zużyty)
  L->>D: POST /authlib-injector/authserver/authenticate
  D-->>L: accessToken, profil (UUID, nick)
  L->>L: tokeny → keyring; widok Start
```
Błędy: `Invite not found` / brak kodu → komunikat przy polu; zajęty nick → podpowiedź; 429 → „spróbuj za chwilę”.

### 2. Logowanie i sesja (V-02)
Start launchera → `validate` tokenu z keyringu → jeśli nieważny, `refresh` → jeśli się nie uda, ekran logowania.
Logowanie: `authenticate` (Yggdrasil) + `POST /drasl/api/v3/login` (token API do funkcji konta, po MVP).

### 3. „GRAJ” (V-03 → V-05 → gra)
```mermaid
sequenceDiagram
  participant UI
  participant C as blop-core
  participant P as packs.<domena>
  participant X as CDN (Modrinth/CF/Mojang)
  UI->>C: play(packId)
  C->>P: GET catalog.json + .sig (ETag)
  C->>C: weryfikacja podpisu, serial ≥ zapamiętany
  C->>P: GET manifest (jeśli sha256 inny niż zainstalowany)
  C->>C: sha256 manifestu; SyncPlanner(instance.json, manifest, wybory opcjonalne)
  C->>X: pobieranie: gra, biblioteki, assety, Java, loader, mody (hashe)
  C->>C: staging → atomowe przeniesienie; usuwanie z mods/; instance.json
  C->>C: odświeżenie tokenu, komenda JVM (+authlib-injector, RAM ≥ minMb)
  C-->>UI: game:started → launcher minimalizuje się
  C-->>UI: game:exited {code} → przywrócenie okna
```
Offline / błąd katalogu: jeśli instancja jest zainstalowana → gra na zainstalowanej wersji z ostrzeżeniem; błąd podpisu → **blokada** aktualizacji
(nie gramy na niezweryfikowanym katalogu, ale można grać na zainstalowanej wersji).

### 4. Publikacja serwera (admin)
`pack.toml` → `pack-builder release` → lockfile, manifest, changelog → `catalog.json` (`serial+1`) → podpis → atomowa podmiana w `public/`.
Gracze dostają zmiany przy następnym GRAJ (i odświeżeniu katalogu przy starcie / co 15 min).
Szczegóły: [pack-builder](pack-builder.md).

### 5. Aktualizacja launchera
CI → GitHub Release + `latest.json` (podpisy Tauri) → launcher (AppImage/NSIS) sprawdza przy starcie i co 6 h → pobiera w tle → pasek
„Uruchom ponownie” (V-08). `.deb`/AUR → tylko informacja z linkiem. Szczegóły: [CI/CD](ci-release.md), [self-update](../04-launcher/self-update.md).

### Źródła prawdy
| Dane | Źródło | Kopia lokalna |
|------|--------|---------------|
| Lista serwerów i wersje | `catalog.json` (podpisany) | cache katalogu + `seenCatalogSerial` |
| Zawartość serwera | manifest wersji | `instance.json` (`managedFiles`) |
| Konta, nicki, skiny | Drasl | tokeny w keyringu |
| Ustawienia gracza | lokalnie | `settings.json`, `instance.json.settings` |
| Wersja launchera | GitHub Releases | — |

## Wpływ na launcher

- Każdy przepływ = jedno zadanie z postępem (`job:progress`) i anulowaniem.
- Kolejność weryfikacji: podpis → sha256 manifestu → hashe plików; żaden plik nie trafia do instancji przed weryfikacją.

## Otwarte pytania

- [ ] Jak często odświeżać katalog w tle (propozycja: przy starcie, co 15 min, przy wejściu w serwer) — dostroić w M5.

## Powiązane

- [Architektura — przegląd](architecture-overview.md).
- [Synchronizacja](../04-launcher/mod-sync.md), [Uruchamianie](../02-minecraft/mc-launch-process.md), [Drasl](../02-minecraft/drasl-auth-server.md).
- [pack-builder](pack-builder.md), [Self-update](../04-launcher/self-update.md), [Widoki](../07-product/views.md).
