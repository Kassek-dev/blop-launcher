---
id: secrets-storage
title: Przechowywanie tokenów i sekretów
category: launcher
status: verified
updated: 2026-12-14
depends_on: [drasl-auth-server, ADR-0008]
related: [ADR-0003, ADR-0014, ADR-0009, ADR-0012, mc-auth-offline, mc-launch-process, blopctl, vps-server, app-structure, data-flows, implementation-readiness, mc-logs-crashes]
sources: [https://docs.rs/keyring/3.6.3/keyring/, https://docs.rs/keyring/3.6.3/keyring/struct.Entry.html, https://docs.rs/keyring/3.6.3/x86_64-pc-windows-msvc/keyring/windows/index.html, https://docs.rs/keyring/3.6.3/keyring/secret_service/index.html, https://learn.microsoft.com/en-us/windows/win32/api/wincred/ns-wincred-credentialw, https://specifications.freedesktop.org/secret-service/latest/]
---

# Przechowywanie tokenów i sekretów

> **TL;DR:** Launcher trzyma na dysku tylko `account.json` (bez tokenu), a `accessToken` Drasla — w sejfie systemu
> przez crate `keyring` 3 (Windows Credential Manager, Linux Secret Service); bez sejfu — plik `account.token` `0600`.
> Hasła (logowanie, peleryna) nigdy nie są zapisywane. Sekrety serwera (`/etc/blop/admin.token`, klucz podpisu
> katalogu, token gier) to pliki `0600` na VPS, poza repo.

## Kontekst

Model kont ([ADR-0003](../01-project/decisions/ADR-0003.md)) opiera się na tokenach Yggdrasil wydawanych przez Drasl
([drasl-auth-server](../02-minecraft/drasl-auth-server.md)). Ten sam `accessToken` uwierzytelnia grę (przez
authlib-injector), API skinów i blop-hub ([ADR-0009](../01-project/decisions/ADR-0009.md)), więc jego wyciek = przejęcie
konta gracza do czasu unieważnienia. [ADR-0008](../01-project/decisions/ADR-0008.md) ustalił: token w sejfie systemu,
fallback — plik `0600`. Po stronie serwera CLAUDE.md (pkt 8) zabrania trzymania sekretów w repo.

## Szczegóły

### Crate `keyring` 3.x — fakty z dokumentacji

- Crate **nie ma domyślnych feature'ów**; magazyny wybiera się jawnie. Bez żadnego feature'a używany jest **magazyn
  mock** (nic nie trwa po wyjściu z procesu) — łatwa pułapka przy błędnej konfiguracji
  ([docs.rs/keyring](https://docs.rs/keyring/3.6.3/keyring/)).
- Magazyny: Windows — `windows-native` (Windows Credential Store); Linux — `linux-native` (keyutils, tylko w pamięci
  jądra), `sync-secret-service` / `async-secret-service` (Secret Service przez D-Bus), warianty łączone
  `linux-native-*-persistent`; macOS — `apple-native`. Sync i async Secret Service wykluczają się (błąd kompilacji).
  `async-secret-service` zawsze szyfruje transport i wymaga runtime'u (`tokio` / `async-io`) oraz `crypto-rust` lub
  `crypto-openssl`.
- API: `Entry::new(service, user)`, `set_password`, `get_password` (`NoEntry`, gdy brak), `delete_credential`
  (`NoEntry`, gdy brak), `set_secret`/`get_secret` dla bajtów; błąd `Ambiguous`, gdy pasuje kilka poświadczeń
  (tylko przy wpisach z innych aplikacji) ([Entry](https://docs.rs/keyring/3.6.3/keyring/struct.Entry.html)).
- Wątki: kod crate'u jest thread-safe, ale magazyny nie — równoległy dostęp do tego samego wpisu „can fail, especially on
  Windows and Linux”; przy Secret Service odradzany jest nawet szybki dostęp z jednego wątku.
- Secret Service + `tokio`: wywołanie z wątku głównego **może się zakleszczyć**
  ([secret_service](https://docs.rs/keyring/3.6.3/keyring/secret_service/index.html)). Wpis trafia do kolekcji
  domyślnej (alias `default`), z atrybutami `service`, `username`, `target` (= `default`) i `application =
  rust-keyring-client`; etykietę widać w GUI (Seahorse / KWalletManager). Pod **WSL brak kolekcji „default”**; headless
  Linux ma „known issues” z D-Bus/gnome-keyring.
- Windows: poświadczenie typu Generic, nazwa celu `username.service`
  ([windows](https://docs.rs/keyring/3.6.3/x86_64-pc-windows-msvc/keyring/windows/index.html)); kolejność
  równoległych zapisów nie jest gwarantowana.

### Systemowe magazyny

| System | Magazyn | Istotne ograniczenia |
|--------|---------|----------------------|
| Windows | Credential Manager, `CRED_TYPE_GENERIC` | blob ≤ `CRED_MAX_CREDENTIAL_BLOB_SIZE` = 5·512 = **2560 B**; `TargetName` (generic) ≤ 32767 znaków; trwałość `CRED_PERSIST_SESSION` / `LOCAL_MACHINE` / `ENTERPRISE` (ten ostatni roaminguje z profilem) ([CREDENTIALW](https://learn.microsoft.com/en-us/windows/win32/api/wincred/ns-wincred-credentialw)) |
| Linux | Secret Service (D-Bus) — implementacje GNOME Keyring, KWallet | kolekcje mogą być zablokowane (prompt odblokowania); transport `plain` albo `dh-ietf1024-sha256-aes128-cbc-pkcs7` ([spec](https://specifications.freedesktop.org/secret-service/latest/)) |

- Jakiej trwałości (`Persist`) używa `keyring` na Windows — dokumentacja modułu tego nie podaje ⚠️ do weryfikacji
  (prawdopodobnie `ENTERPRISE`, z pamięci modelu).
- Limit 2560 B dotyczy bloba; `keyring` zapisuje hasło jako UTF-16 ⚠️ do weryfikacji — wtedy realny limit to ~1280 znaków.
  Token Drasla mieści się z zapasem, jeśli nie jest długim JWT ⚠️ do weryfikacji (długość tokenu Drasla).

### Jak to robi nasz launcher (kod)

- `app/crates/blop-core/Cargo.toml`: feature `client` (domyślny) = `dep:keyring`; `keyring = "3"` z
  `windows-native`, `async-secret-service`, `tokio`, `crypto-rust` (czysty Rust/zbus, bez libdbus/OpenSSL).
  `blopctl` buduje `blop-core` z `default-features = false` — serwer nie ciągnie D-Bus ([blopctl](../08-architecture/blopctl.md)).
- `blop-core/src/auth/store.rs`:
  - `account.json` w `<data>` (`%APPDATA%\blop-launcher` / `~/.local/share/blop-launcher`) — `Session` bez
    `access_token` (`#[serde(skip)]`); zawiera `auth_server`, `username`, `profile_id`, `profile_name`, `client_token`.
  - Token: `Entry::new("blop-launcher", "<auth_server>|<username>")` → `set_password`. Udany zapis usuwa ewentualny
    stary `account.token`. Błąd keyringu → `tracing::warn!` i zapis do `<data>/account.token` (Unix: `0600`; Windows:
    zwykły plik w profilu użytkownika).
  - Odczyt: najpierw `account.token` (jeśli niepusty), potem keyring; brak tokenu → `None` (ponowne logowanie).
  - `clear` (wylogowanie): `delete_credential` + usunięcie obu plików.
  - Wszystkie wywołania keyringu idą przez `tokio::task::spawn_blocking` — zgodne z ostrzeżeniem o zakleszczeniu.
- Spike S-8 ([implementation-readiness](../08-architecture/implementation-readiness.md)): Linux/KWallet działa; bez D-Bus
  działa fallback. Windows Credential Manager — „do sprawdzenia w aplikacji” (brak zapisanego testu).
- **Hub** nie ma własnego tokenu po stronie launchera: `HubClient` używa `Authorization: Bearer <Drasl access token>`
  (`server/hub/src/server.ts`, `blop-core/src/hub.rs`); `with_token` przy odrzuceniu robi jednokrotny `refresh`.
- **Peleryna** ([ADR-0014](../01-project/decisions/ADR-0014.md)): hasło konta podawane przy każdej zmianie,
  `POST /drasl/api/v3/login` → token API tylko w pamięci na czas wywołania (`auth/cape.rs`, komenda w
  `src-tauri/src/commands/social.rs`). Hasła logowania/rejestracji (`commands/auth.rs`) też nie są zapisywane.
- **Zmiana hasła** (F-59, `auth/password.rs`): `POST /login` obecnym hasłem → `PATCH /drasl/api/v3/user`. Sprawdzone na
  Draslu 4.0.2 (2026-12-16): zmiana hasła unieważnia wszystkie sesje Yggdrasil konta, także bieżącą, więc launcher od
  razu loguje się nowym hasłem; w czasie gry i pobierania jest zablokowana. Tokeny API zostają ważne, dlatego launcher
  wysyła też `resetApiToken` — poza kontem admina, bo jego tokenu (`/etc/blop/admin.token`) używa `blopctl`.
  Ten token wymienia `blopctl admin rotate-token` (`PATCH /user` z `resetApiToken`, ponowne logowanie, zapis); launcher
  podpowiada to po zmianie hasła na koncie admina. `admin login` zwraca ten sam token, więc go nie unieważnia.
- **Reset hasła gracza przez admina** (panel, `blopctl user password`; od 1.0.4) też wysyła `resetApiToken` — poza kontem, którego
  używa `blopctl`: tam komenda podpowiada `admin rotate-token`.
- **Token w procesie gry**: `--accessToken` trafia do argumentów JVM ([mc-launch-process](../02-minecraft/mc-launch-process.md));
  w `<data>/logs/game-*.log` linia komendy jest maskowana (`CommandLine::display_masked`), ale argumenty procesu są
  widoczne dla innych procesów tego użytkownika (np. `ps`, Menedżer zadań) — ograniczenie wspólne dla launcherów MC.

### Sekrety po stronie serwera (VPS)

| Sekret | Gdzie | Kto tworzy |
|--------|-------|-----------|
| token admina Drasla | `/etc/blop/admin.token`, `0600` | `blopctl admin login` (`drasl.rs`) |
| klucz podpisu katalogu Ed25519 | `/var/lib/blop/secrets/catalog-signing.key` (publiczny `.pub` obok) | `blopctl setup` (raz; odtworzenie zachowuje klucz); wymagany w kopii zapasowej |
| token serwerów gry (hub) | `/var/lib/blop/hub/game-token` (maszyna usług) lub `<games>/.hub-token` (maszyna tylko-gra), `0600` | `blopctl game token` (`report.rs`) |
| kopia ustawień serwera | `/var/lib/blop/blop.toml.backup`, `0600` (`backup.rs`) | `blopctl backup` |
| klucze wydań (updater Tauri, `BLOPCTL_SIGNING_KEY`) | sekrety GitHub Actions | właściciel |

`.gitignore` wyklucza `.env*` (poza przykładami dev/rehearsal), `*.key`, `*.pem`, `server/data/`.

## Wpływ na launcher

- Utrzymać zasadę: na dysku jawnie tylko dane nie-sekretne; `access_token` wyłącznie w keyringu lub pliku `0600`.
- Fallback do pliku jest cichy dla gracza (tylko `warn` w logu) — warto pokazać informację w Ustawieniach/Koncie.
- Na Windows fallback nie ustawia ACL — plik dziedziczy uprawnienia `%APPDATA%` (zwykle tylko użytkownik + admin).
- Nie wywoływać keyringu współbieżnie (jeden zapis/odczyt naraz) — dokumentacja ostrzega przed wyścigami.
- Przy zmianie nazwy serwera auth (`auth_server`) zmienia się klucz wpisu — stary wpis zostaje w sejfie, dopóki `clear` go nie usunie.
- Logi wysyłane do huba (F-26) przechodzą przez maskowanie tokenu i zamianę `$HOME` na `~` — zob. [mc-logs-crashes](../02-minecraft/mc-logs-crashes.md).

## Otwarte pytania

- [ ] Przetestować Credential Manager na Windows w zbudowanej aplikacji (zapis, restart, wylogowanie) — S-8 zamknięty tylko dla Linuksa.
- [ ] Czy pokazywać graczowi ostrzeżenie, gdy token wylądował w `account.token` (brak Secret Service)? Rekomendacja: tak, dyskretnie w widoku Konto.
- [ ] Czy na Windows fallback do pliku jest w ogóle potrzebny, czy raczej błąd + ponowne logowanie przy każdym starcie?
- [ ] Zmierzyć długość `accessToken` Drasla względem limitu 2560 B bloba Credential Managera.
- [x] Czy wylogowanie unieważnia token na serwerze? Tak — komenda wylogowania w `src-tauri/src/commands/auth.rs` wywołuje `invalidate` (best effort), potem `store::clear`.

## Powiązane

- [Drasl — serwer auth](../02-minecraft/drasl-auth-server.md) — źródło tokenów Yggdrasil.
- [ADR-0008](../01-project/decisions/ADR-0008.md) — decyzja: keyring + fallback `0600`, katalogi danych.
- [ADR-0003](../01-project/decisions/ADR-0003.md) — model kont Blop.
- [ADR-0014](../01-project/decisions/ADR-0014.md) — hasło przy zmianie peleryny, bez trwałego tokenu API.
- [ADR-0009](../01-project/decisions/ADR-0009.md) — blop-hub uwierzytelniany tokenem Drasla.
- [ADR-0012](../01-project/decisions/ADR-0012.md) — serwery gry i token raportów do huba.
- [Konta offline](../02-minecraft/mc-auth-offline.md) — kontekst kont bez Microsoftu.
- [Proces uruchamiania](../02-minecraft/mc-launch-process.md) — token w argumentach gry.
- [blopctl](../08-architecture/blopctl.md), [Serwer VPS](../08-architecture/vps-server.md) — sekrety po stronie serwera.
- [Struktura aplikacji](../08-architecture/app-structure.md), [Przepływy danych](../08-architecture/data-flows.md) — moduł `auth::store`.
- [Gotowość implementacji](../08-architecture/implementation-readiness.md) — spike S-8.
- [Logi i awarie gry](../02-minecraft/mc-logs-crashes.md) — maskowanie tokenu w logach.
