---
id: data-flows
title: Przepływy danych
category: architecture
status: verified
updated: 2026-12-14
depends_on: [architecture-overview, ADR-0006, ADR-0008]
related: [mod-sync, mc-launch-process, drasl-auth-server, pack-builder, self-update, views, ADR-0009, ADR-0013, ADR-0015, ADR-0016, ADR-0017]
sources: [https://github.com/yushijinhun/authlib-injector, https://github.com/unmojang/drasl, https://docs.modrinth.com/api/, https://v2.tauri.app/plugin/updater/, https://v2.tauri.app/plugin/deep-linking/]
---

# Przepływy danych

> **TL;DR:** Kluczowe przepływy: zaproszenie i rejestracja, logowanie/sesja, katalog, „GRAJ” (paczka serwera), hub (obecność,
> znajomi, „Zagraj ze mną”), paczki lokalne, udostępnianie paczek znajomym i propozycje dla admina (0.7.0), publikacja przez
> admina i aktualizacja launchera. Każdy ma źródło prawdy i zachowanie przy błędzie. Stan zgodny z kodem 0.7.0.

## Kontekst

Łączy decyzje z [ADR-0006](../01-project/decisions/ADR-0006.md) (format, podpis), [ADR-0007](../01-project/decisions/ADR-0007.md) (serwer),
[ADR-0008](../01-project/decisions/ADR-0008.md) (konta, dystrybucja), [ADR-0009](../01-project/decisions/ADR-0009.md) (hub),
[ADR-0015](../01-project/decisions/ADR-0015.md) (paczki lokalne), [ADR-0016](../01-project/decisions/ADR-0016.md) i
[ADR-0017](../01-project/decisions/ADR-0017.md) (paczki ze znajomymi) z widokami z [views](../07-product/views.md).
Kod: `blop-core::{auth, packs, play, sync, hub, local, share}` i komendy w `app/src-tauri/src/commands/`.

## Szczegóły

### 1. Zaproszenie i rejestracja (V-01, F-18)
```mermaid
sequenceDiagram
  actor A as Admin
  participant D as Drasl
  actor N as Nowy gracz
  participant L as Launcher
  A->>D: blopctl invite (API Drasla)
  A-->>N: link blop://invite/KOD + link do pobrania
  N->>L: otwiera link (deep link / single-instance → InviteLink, zimny start → invite_pending)
  L->>D: POST /drasl/api/v3/users {username, password, inviteCode, playerName}
  D-->>L: konto (kod zużyty)
  L->>D: POST /authlib-injector/authserver/authenticate
  D-->>L: accessToken, profil (UUID, nick)
  L->>L: account.json + token w keyringu (bez keyringa: account.token 0600); widok Start
```
Adres Drasla (`authServer`) launcher bierze z podpisanego katalogu. Błędy Drasla mapowane na `auth.invite`, `auth.taken`,
`auth.rules`, `auth.invalid`; 429/5xx → `network`.

### 2. Logowanie i sesja (V-02)
- Logowanie: tylko Yggdrasil `authenticate` (bez tokenu API v3 — ~~`POST /drasl/api/v3/login` przy logowaniu~~ nie jest
  wywoływane). Token API v3 launcher bierze **tylko przy zmianie peleryny**, pytając o hasło i nie zapisując tokenu
  ([ADR-0014](../01-project/decisions/ADR-0014.md)).
- Przed „Graj” i przy starcie: `ensure_fresh` = `validate` → przy odmowie `refresh` → przy odmowie `auth.expired` (ekran logowania).
  Brak sieci → `Freshness::Offline`: sesja zostaje, można grać na zainstalowanej wersji.
- Wylogowanie: `invalidate` (błędy ignorowane) + usunięcie lokalnej sesji.

### 3. Katalog
`packs::load_catalog`: `GET catalog.json` + `catalog.json.sig` (bez ETag — zawsze pełne pobranie) → weryfikacja Ed25519 (`keyId` →
klucz wkompilowany) → `serial` ≥ zapamiętany (maksimum z `settings.json.seenCatalogSerial` i `cache/catalog.serial`; mniejszy →
błąd `rollback`) → zapis kopii w `cache/`. Bez sieci: weryfikacja i użycie kopii z `cache/` (flaga `offline`). Assety
(ikony, banery, manifesty) z `cache/assets/<sha256>`. UI odświeża katalog przy starcie launchera, po uruchomieniu gry i co 10 min (poza zadaniem).

### 4. „GRAJ” — paczka serwera (V-03 → V-05 → gra)
```mermaid
sequenceDiagram
  participant UI
  participant T as src-tauri (pack_play)
  participant C as blop-core
  participant P as packs.<domena>
  participant X as Mojang / loader / Modrinth
  participant H as hub
  UI->>T: pack_play(packId, repair, launch, join)
  T->>T: blokada zadania (inaczej `busy`)
  T->>C: ensure_fresh (validate/refresh)
  T->>C: load_catalog (podpis, serial)
  C->>P: manifest (sha256 z katalogu; kopia w instances/<id>)
  C->>X: Java, gra, loader, mody (hashe), authlib-injector
  C->>C: sync.plan → apply (.staging → przeniesienie, usuwanie) → instance.json
  C->>C: komenda JVM (+authlib-injector z prefetch metadanych, RAM, Quick Play przy auto-connect lub join)
  T->>T: spawn → log logs/game-<id>.log
  T-->>UI: PlayStarted {version, changes, downloaded, deleted, offline}
  UI->>UI: afterLaunch: minimalizuj / ukryj do zasobnika / zamknij
  T->>H: presence playing {packId, packName}
  T-->>UI: game-exited {packId, code, seconds, crash?}
```
- `repair` = pełna weryfikacja hashy (`Verify::Full`), inaczej szybka (rozmiar); `launch = false` = samo „Napraw pliki”.
- Offline / błąd sieci przy katalogu: gra na zainstalowanej wersji z kopią katalogu (`offline = true`). Zły podpis lub `rollback`
  → **blokada** (nie gramy na niezweryfikowanym katalogu).
- Po wyjściu z kodem ≠ 0: `crash::analyze` (końcówka logu, crash-report, podpowiedź) → okno V-09; „Wyślij do admina” →
  `POST /v1/reports` w hubie (F-26).

### 5. Hub: obecność, znajomi, „Zagraj ze mną” (ADR-0009, ADR-0013)
- Wszystkie żądania: `https://hub.<domena>/v1/...` z `Authorization: Bearer <accessToken Drasla>`; hub sprawdza token w Draslu.
  Adres `hubServer` z katalogu.
- Obecność: pętla w powłoce (`commands/social.rs`) — `POST /v1/presence` co 60 s (heartbeat) i od razu przy zmianie stanu
  (`online` / `playing` z `packId` / paczka lokalna z `local`, `server`, `fingerprint`); `DELETE /v1/presence` przy zamknięciu.
- `GET /v1/friends`: znajomi (z `join`), prośby, zaproszenia do gry (`playInvites`), udostępnienia (`shares`). UI odpytuje co 30 s
  (widok Znajomi częściej); nowości → `friends-changed` i powiadomienie systemowe (F-36), gdy okno jest ukryte.
- „Zaproś” → `POST /v1/play-invites {to}`; hub przyjmuje je, gdy nadawca jest na serwerze swojej paczki, albo (0.7.0) gdy gra
  w paczkę lokalną z adresem serwera (bez adresu: `local_no_server`). Zaproszenie z paczki lokalnej ważne, dopóki nadawca gra
  w ten sam zestaw modów (`local:<fingerprint>`).
- „Dołącz” u odbiorcy: paczka serwera → `pack_play(join = true)` (Quick Play na adres z katalogu); paczka lokalna → moja paczka
  o tym samym `fingerprint` (MC + loader + posortowane sha1 włączonych modów) i `local_play(join)` z adresem **nadawcy**
  (`LocalServer::parse`). Bez pasującej paczki: przycisk nieaktywny, „poproś o udostępnienie”.
- Serwery gry (`blopctl game`) raportują stan `PUT /v1/game-servers/<pack>` tokenem serwera; launcher czyta `GET /v1/game-servers`.

### 6. Paczki lokalne (ADR-0015, 0.6.0)
- Stan: `local-packs/<id>/pack.json` (`schemas/local-pack.schema.json`) + `.minecraft/`. Źródło prawdy = `pack.json` na dysku
  gracza; nic nie trafia na serwer, dopóki gracz nie udostępni paczki.
- Tworzenie: kreator (wersja MC z `loaders::versions` — Fabric meta, NeoForge/Forge Maven; najnowszy stabilny loader),
  kopia paczki serwera (`copy_server_pack`), duplikat.
- Treść zmienia się **od razu przy akcji gracza** (`local_add/remove/toggle/update_apply`): `modrinth::resolve` wybiera wersję
  zgodną z MC i loaderem plus zależności `required`; aktualizacje — po hashach (Modrinth „latest versions from hashes”).
  Operacje na jednej paczce szeregowane `local::lock(id)`.
- „Graj”: `check_files` (szybko: rozmiar, „Napraw”: hash) → `repair` (dociąga brakujące) → `prepare_local` → spawn; UI używa
  id zadań i zdarzeń `local:<id>`.

### 7. Udostępnianie paczek znajomym i propozycje (ADR-0016, ADR-0017, 0.7.0)
```mermaid
sequenceDiagram
  participant A as Launcher nadawcy
  participant H as hub
  participant B as Launcher odbiorcy
  participant M as Modrinth
  A->>A: share::export — opis (włączone pozycje z Modrinth) + zip config/ (≤5 MB / 20 MB / 2000 plików)
  A->>H: POST /v1/shares {to[], pack, configs(base64)}
  H->>H: sprawdza znajomych, limity, sha256 zipu → pack_shares + /data/shares/<sha256>.zip
  B->>H: GET /v1/friends → shares[] (skrót)
  B->>H: GET /v1/shares/<id> (pełny opis), share::check
  B->>H: GET /v1/shares/<id>/configs (zip)
  B->>M: pliki modów (wersje z opisu, hashe)
  B->>B: nowa paczka: new_shared + apply_shared (origin sharedBy/sourceId) albo aktualizacja kopii
  B->>H: DELETE /v1/shares/<id>
```
- Pozycje spoza Modrinth i wyłączone nie są wysyłane (`skipped` w opisie); `options.txt` i światy też nie.
- Rozpoznanie nowej wersji kopii: istniejąca paczka z tym samym `sharedBy` + `sourceId` (`find_shared`) → `share_preview` pokazuje
  różnice (`shared_diff`); `share_update` z opcjami: zostaw moje dodatki (`own: true`), weź configi (stary `config/` →
  `config-backups/`).
- `unpack_configs` odrzuca dowiązania, ścieżki bezwzględne, `..` i przekroczenie limitów; hub nigdy nie otwiera zipu.
- Propozycja dla admina (F-31): `POST /v1/proposals {pack, configs?, comment}` (vanilla odrzucana: `400 vanilla`) → admin:
  `blopctl pack proposals` → `blopctl pack import <nr> <id>` → `pack.toml` + `overrides/config/` → dalej zwykłe `pack release`.

### 8. Publikacja serwera (admin)
`pack.toml` → `blopctl pack release` → lockfile, manifest, changelog → `catalog.json` (`serial+1`) → podpis → atomowa podmiana
w katalogu publikowanym przez Caddy (+ auto-ogłoszenie nowej wersji, chyba że `--no-announce`). Gracze dostają zmiany przy
następnym odświeżeniu katalogu (co 10 min) i „Graj”. Szczegóły: [pack-builder](pack-builder.md).

### 9. Aktualizacja launchera
CI → GitHub Release + `latest.json` (podpisy minisign) → launcher sprawdza przy starcie i co 6 h → AppImage/NSIS pobiera w tle →
pasek „Uruchom ponownie” (V-08) albo instalacja przy zamknięciu. `.deb` i buildy dev → tylko informacja z linkiem.
Szczegóły: [CI/CD](ci-release.md), [self-update](../04-launcher/self-update.md).

### Źródła prawdy
| Dane | Źródło | Kopia lokalna |
|------|--------|---------------|
| Lista serwerów, wersje, ogłoszenia, adresy usług | `catalog.json` (podpisany) | `cache/catalog.json(.sig)`, `catalog.serial`, `seenCatalogSerial` |
| Zawartość paczki serwera | manifest wersji | `instance.json` (pliki zarządzane) + kopia manifestu |
| Zawartość paczki lokalnej | `local-packs/<id>/pack.json` (u gracza) | — |
| Udostępniona paczka | opis + zip w hubie (7 dni) | po dodaniu: zwykła paczka lokalna z `origin` |
| Konta, nicki, skiny, peleryny | Drasl | `account.json` + token w keyringu |
| Znajomi, obecność, zaproszenia | hub (SQLite) | — (odpytywanie) |
| Ustawienia gracza | lokalnie | `settings.json`, `instance.json.settings`, `pack.json` |
| Wersja launchera | GitHub Releases | — |

## Wpływ na launcher

- Zadania „play/sync” to jedno zadanie z postępem (`job-progress`) i anulowaniem (`job_cancel`); naraz tylko jedno.
- Kolejność weryfikacji: podpis → serial → sha256 manifestu → hashe plików; żaden plik nie trafia do instancji przed weryfikacją.
- Dane od znajomych (opis, zip) są niezaufane: walidacja w `share::check` / `unpack_configs` po stronie launchera, nie w hubie.
- Funkcje hubu są „miękkie”: błąd huba nie blokuje gry (obecność, zaproszenia po prostu nie działają).

## Otwarte pytania

- [x] Jak często odświeżać katalog w tle → przy starcie, po uruchomieniu gry i co 10 min, gdy okno widoczne i nie trwa zadanie
      (`App.svelte`, F-34).
- [ ] Katalog pobierany zawsze w całości (bez ETag/`If-None-Match`) — przy obecnym rozmiarze bez znaczenia; czy dodać przy
      większej liczbie paczek i ogłoszeń?
- [ ] Odpytywanie huba co 30 s zamiast push (SSE/WebSocket) — wystarczy dla grupy znajomych, ale opóźnia zaproszenia „Graj ze mną”.

## Powiązane

- [Architektura — przegląd](architecture-overview.md).
- [Synchronizacja](../04-launcher/mod-sync.md), [Uruchamianie](../02-minecraft/mc-launch-process.md), [Drasl](../02-minecraft/drasl-auth-server.md).
- [pack-builder](pack-builder.md), [Self-update](../04-launcher/self-update.md), [Widoki](../07-product/views.md).
- [ADR-0009](../01-project/decisions/ADR-0009.md) (hub), [ADR-0013](../01-project/decisions/ADR-0013.md) (Dołącz),
  [ADR-0015](../01-project/decisions/ADR-0015.md) (paczki lokalne), [ADR-0016](../01-project/decisions/ADR-0016.md),
  [ADR-0017](../01-project/decisions/ADR-0017.md) (udostępnianie).
