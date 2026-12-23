---
id: drasl-auth-server
title: Drasl — serwer kont Blop (Yggdrasil)
category: minecraft
status: verified
updated: 2026-12-23
depends_on: [mc-auth-offline]
related: [ADR-0003, mc-auth-microsoft, vps-server, mc-launch-process]
sources: [https://github.com/unmojang/drasl, https://github.com/unmojang/drasl/blob/master/doc/configuration.md, https://github.com/unmojang/drasl/blob/v4.0.2/doc/release-notes.md, https://github.com/unmojang/drasl/blob/v4.0.2/doc/usage.md, https://github.com/unmojang/drasl/blob/v4.0.2/doc/configuration.md, https://github.com/unmojang/drasl/blob/v4.0.2/api.go, https://github.com/unmojang/drasl/blob/v4.0.2/main.go, https://github.com/unmojang/drasl/blob/v4.0.2/auth.go, https://github.com/unmojang/drasl/blob/v4.0.2/user.go, https://github.com/unmojang/drasl/blob/v4.0.2/model.go, https://github.com/unmojang/drasl/blob/v4.0.2/config.go, https://github.com/unmojang/drasl/blob/v4.0.2/authlib_injector.go, https://api.github.com/repos/unmojang/drasl/tags, https://yushijinhun.github.io/authlib-injector/en/yggdrasil-server-technical-specification.html, https://yushijinhun.github.io/authlib-injector/en/launcher-technical-specification.html, https://github.com/yushijinhun/authlib-injector/blob/develop/README.en.md, https://login.microsoftonline.com/consumers/v2.0/.well-known/openid-configuration, https://learn.microsoft.com/en-us/entra/identity-platform/quickstart-register-app, https://learn.microsoft.com/en-us/entra/fundamentals/create-new-tenant, https://learn.microsoft.com/en-us/azure/cost-management-billing/manage/microsoft-entra-id-free]
---

# Drasl — serwer kont Blop (Yggdrasil)

> **TL;DR:** Drasl (najnowszy tag **v4.0.2**, API **v3** od 4.0.0) to self-hosted serwer kont zgodny z
> Yggdrasil/authlib-injector. Obsługuje kody zaproszeń, logowanie przez dowolnego dostawcę **OIDC** (z łączeniem
> istniejącego konta) oraz import istniejącego gracza premium z zachowaniem UUID (weryfikacja „wyzwaniem skina”).
> Konto powiązane z OIDC loguje się w launcherze **Minecraft Tokenem** zamiast hasła (Yggdrasil `authenticate`).

## Kontekst

Wybrany model kont: [ADR-0003](../01-project/decisions/ADR-0003.md) — wszyscy przez konta Blop.
Właściciel chce dodatkowo móc **połączyć konto Blop z kontem Microsoft**, podobnie jak w Modrinth ([R-13](../01-project/requirements.md)),
oraz rejestracji przez **kody zaproszeń** ([R-14](../01-project/requirements.md)).

## Szczegóły

### Wersje
- Tagi w repozytorium: `v4.0.2` (najnowszy, 2026-12-14), `v4.0.1`, `v4.0.0`, `v3.4.x`… — repo nie publikuje GitHub Releases, tylko tagi.
  Używamy obrazu `unmojang/drasl:4.0.2` (`server/compose.yaml`).
- 4.0.0 (release notes): „API version bumped to 3”; w `APICreatePlayerRequest`/`APICreateUserRequest` pole `existingPlayer`
  zastąpione przez `fallbackApiServer`; przebudowana konfiguracja rejestracji (osobno hasło i OIDC); usunięte opcje
  przestarzałe w 3.0.0; tekstury nazywane po SHA256 (URL-e tekstur z 3.x nieważne); OIDC wymaga zakresu `profile`.
- Zmiana domyślnego zachowania w 4.0.0: użytkownicy mogą dodawać/usuwać graczy, gdy globalne `CreateNewPlayer.Allow = true`
  **lub** istnieją wpisy `[[ImportExistingPlayer]]` (dawne `AllowAddingDeletingPlayers` znika). Limit graczy na
  użytkownika: `DefaultMaxPlayerCount` (domyślnie `1`, `config.go`).

### Kluczowe ustawienia (config TOML, nazwy wg dokumentacji/`config.go` 4.0.2)
| Funkcja | Ustawienia | Uwagi |
|---------|-----------|-------|
| Kody zaproszeń | `RequireInvite` (domyślnie `false`) w `[RegistrationUsernamePassword.CreateNewPlayer]`, `[RegistrationOIDC.CreateNewPlayer]` i wariantach `ImportExistingPlayer` | Każda ścieżka konfigurowana osobno. Linki generuje admin (`DefaultAdmins`) w panelu lub `POST /drasl/api/v3/invites` |
| Logowanie OIDC | `[[RegistrationOIDC]]`: `Name`, `Issuer`, `ClientID`, `ClientSecret`/`ClientSecretFile` (nie oba), `PKCE` (opcjonalne — bez ustawienia wykrywane z discovery), `AllowChoosingPlayerName` (domyślnie `true`) | Zakresy `openid profile email`; redirect `$BaseURL/web/oidc-callback/$Name`; **e-mail staje się nazwą użytkownika Drasl**, nick gracza z `preferred_username` (lub do wyboru) |
| Łączenie konta z OIDC | istniejące konto Drasl można powiązać z ≥1 dostawcą OIDC (też API `POST /drasl/api/v3/user/oidc-identities`) | Po powiązaniu logowanie **hasłem** do web UI i Minecrafta wyłączone (`auth.go`, `user.go`) |
| Tylko OIDC | `AllowPasswordLogin = false` (domyślnie `true`) | Launchery logują się wtedy Minecraft Tokenem |
| Import gracza premium | `[[ImportExistingPlayer]]` (+ `[[RegistrationUsernamePassword.ImportExistingPlayer]]`, `[[RegistrationOIDC.ImportExistingPlayer]]`): `FallbackAPIServerNickname`, `RequireSkinVerification` (domyślnie `false`) | Gracz Drasl dostaje **UUID istniejącego gracza**; własność potwierdzana ustawieniem wskazanego skina (`GET /drasl/api/v3/challenge-skin`) |
| Konta Mojang jako fallback | `[[FallbackAPIServers]]` z `DiscoveryMinecraftClientURL = "https://discovery.minecraftservices.com/minecraft/client"` (albo `AuthlibInjectorURL` dla innych serwerów — tylko jedno z dwóch) | „Mixed authentication” nie działa z `enforce-secure-profile=true` ani z `SignPublicKeys = true` na 1.21+ |
| Skiny | `ForwardSkins` (domyślnie `true`) | Gdy gracz nie ma skina/peleryny w Drasl, serwowany jest z fallbacku |
| Fallback — inne | `DenyUnknownUsers` (domyślnie `false`, działa jak whitelist), `EnableAuthentication` (domyślnie `true`) | |
| UUID nowych graczy | `PlayerUUIDGeneration` (domyślnie `"random"`, alternatywa `"offline"` = UUID v3 z `OfflinePlayer:<nick>`) | API zwraca też `offlineUuid` gracza (do serwerów `online-mode=false`) |
| Hasła | `MinPasswordLength` (domyślnie `8`) | Odrzucane gdy `len(password) < 8` (bajty) — **8 znaków wystarcza**, mimo komunikatu „must be longer than 8 characters” (`model.go`) |
| Podpis kluczy czatu | `SignPublicKeys` (domyślnie `true`) | Metadane `/authlib-injector` ogłaszają `feature.enable_profile_key` i `feature.non_email_login` (`authlib_injector.go`) |
| Inne | `AllowChangingPlayerName` (domyślnie `true`), `AllowSkins`, `AllowCapes`, `AllowTextureFromURL` (domyślnie `false`) | |

Przestarzałe w 4.0.0 (działają do następnej wersji głównej): `RegistrationNewPlayer`, `RegistrationExistingPlayer`,
top-level `[ImportExistingPlayer]` (pojedyncza tabela), globalne `ForwardSkins`.

### Microsoft jako dostawca OIDC ⚠️ do weryfikacji (spike)
- Dokumentacja Drasl podaje tylko przykład Kanidm. Microsoft identity platform jest dostawcą OIDC, ale discovery dla
  `https://login.microsoftonline.com/consumers/v2.0` zwraca **`issuer` = `https://login.microsoftonline.com/9188040d-6c67-4c5b-b112-36a304b66dad/v2.0`**
  (stały tenant kont osobistych), a dla `common` — szablon `{tenantid}`. Drasl używa biblioteki `zitadel/oidc`
  (`rp.NewRelyingPartyOIDC`), która porównuje issuer z discovery — stąd przypuszczalnie trzeba wpisać `Issuer` w wersji
  z GUID (jego discovery zwraca zgodny issuer; sprawdzone 2026-12-14). Nie testowane z Drasl.
- Discovery Microsoftu **nie** zawiera `code_challenge_methods_supported`, więc automatyczne wykrywanie PKCE w Drasl
  prawdopodobnie je wyłączy — przy aplikacji typu web z `ClientSecret` to nie problem; ewentualnie `PKCE = true` jawnie.
- Wystarczy zwykła rejestracja aplikacji w Entra (zakresy `openid profile email`, sekret klienta, redirect
  `$BaseURL/web/oidc-callback/Microsoft`) — **bez** zatwierdzenia przez Mojang (to dotyczy tylko Minecraft Services API,
  zob. [mc-auth-microsoft](mc-auth-microsoft.md)).
- **Koszt i konto (stan 2026-12-15):** rejestracja aplikacji wymaga katalogu (tenanta) Entra; dokumentacja
  „Register an app” wymaga „Azure account that has an active subscription”, a nowe tenanty Workforce tworzą tylko
  klienci płacący lub przez darmowe konto Azure. Darmowe konto Azure wymaga **karty płatniczej** (nie przedpłaconej ani
  wirtualnej; tymczasowa blokada ok. 1 USD) i telefonu; Entra ID Free „has no product charges”. Po 30 dniach próbne konto
  trzeba przełączyć na pay-as-you-go, żeby subskrypcja pozostała aktywna — płaci się tylko za użyte usługi, a sama
  rejestracja aplikacji i logowanie OIDC nie są płatne. Komunikat „application registrations outside a directory are
  deprecated” (konto osobiste bez tenanta) — rejestracja bez tenanta już nie działa. Weryfikacja wydawcy ani zgoda
  Microsoftu nie są wymagane dla zakresów `openid profile email` (nie znaleziono takiego wymogu; Minecraft Services API to
  osobna sprawa). Typ kont: **„Personal Microsoft accounts only”** → `Issuer` z GUID `9188040d-…` (wyżej). Sekret klienta
  wygasa (maks. 24 mies.) — trzeba go odnawiać.
- **Skutki po stronie Blop (do decyzji przed wdrożeniem):** po powiązaniu konta z OIDC Drasl **wyłącza logowanie hasłem**
  (www i Minecraft) → launcher musi logować Minecraft Tokenem (`authenticate` go przyjmuje zamiast hasła), peleryny przez
  `POST /drasl/api/v3/login` przestają działać, a panel www admina loguje hasłem Drasla — admin nie powinien łączyć konta
  (albo panel potrzebuje innej ścieżki). Nowe konta przez OIDC dostają **e-mail jako nazwę użytkownika**.
- OIDC Microsoft potwierdza **tożsamość konta Microsoft** (e-mail), a nie posiadanie Minecrafta. Posiadanie gry i UUID
  premium potwierdza osobno `ImportExistingPlayer` + `RequireSkinVerification`.

### Integracja z launcherem
- API Yggdrasil: `authenticate`, `refresh`, `validate`, `invalidate`, `signout` (spec authlib-injector) pod
  `/authlib-injector/authserver/*` (aliasy `/auth/*`); metadane authlib-injector pod `GET /authlib-injector`.
- `authenticate` przyjmuje jako `username` **nick gracza albo nazwę użytkownika Drasl**, a jako `password` **hasło albo
  Minecraft Token** użytkownika (porównanie z `user.MinecraftToken` przed sprawdzeniem hasła — `auth.go`). Konto z OIDC
  lub przy `AllowPasswordLogin = false` → tylko Minecraft Token. Tak samo opisuje to `doc/usage.md` (Fjord Launcher:
  „your Drasl password or Minecraft Token”).
- Drasl ustawia na **każdej** odpowiedzi nagłówek `X-Authlib-Injector-API-Location: <BaseURL>/authlib-injector` (middleware w `main.go`).
- Launcher (spec authlib-injector): `-javaagent:<jar>=<API>` przed klasą główną; opcjonalnie
  `-Dauthlibinjector.yggdrasil.prefetched=<base64 metadanych>` (szybszy start, brak zależności od sieci przy starcie);
  `${user_type}` = `mojang`; launcher nie może degradować HTTPS → HTTP; przechowywać tylko tokeny, nie hasło.
- Własne API Drasl pod `/drasl/api/v3` (`API_MAJOR_VERSION = 3` w `api.go`; Swagger: `GET /drasl/api/v3/openapi.json`).
  Trasy w 4.0.2: `users` (GET/POST), `users/{uuid}` i `user` (GET/PATCH/DELETE), `players` (GET/POST),
  `players/{uuid}` (GET/PATCH/DELETE), `user/oidc-identities` i `users/{uuid}/oidc-identities` (POST/DELETE),
  `invites` (GET/POST), `invites/{code}` (DELETE), `challenge-skin` (GET), `login` (POST). Najważniejsze dla nas:
  - `POST /drasl/api/v3/users` — rejestracja **bez tokenu** (`username`, `password`, `inviteCode`, `playerName`, `chosenUuid`, `skinModel`, `skinBase64`, `requestApiToken`, `fallbackApiServer`); `inviteCode` admin może pominąć; kod zaproszenia zużywany,
  - `POST /drasl/api/v3/login` — `{username, password}` → `{user, apiToken}`; **nie** dla kont OIDC (401 „Password login is not allowed.”),
  - `PATCH /drasl/api/v3/players/{uuid}` — skin/peleryna (`skinBase64`, `skinModel`, `deleteSkin`, `capeBase64`, `deleteCape`) przez właściciela,
  - `POST /drasl/api/v3/invites` — tylko admin → `{code, url}`; link www: `/web/registration?invite=<kod>`.
- **Potwierdzone na Drasl 4.0.2 w dev-stacku (spike S-1, 2026-12-11, `server/seed/smoke.ts`)**: rejestracja bez kodu → 400
  „Registration requires an invite.”; z kodem i bez tokenu → 200 + `apiToken`; ponowne użycie kodu → 400 „Invite not found.”;
  `authenticate` → 200, `validate` → 204, `refresh` → 200 (nowy token); `sessionserver/session/minecraft/join` → 204 i
  `hasJoined` → 200 z profilem; `POST /drasl/api/v3/login` → 200.
- **Pierwszy admin**: przy pustej bazie i `RequireInvite` Drasl wypisuje w logu „No users found! Here's an invite URL: …”
  (`main.go`, `doc/usage.md`); rejestracja tym kodem nicku z `DefaultAdmins` daje konto admina (tak robi `server/dev.sh seed`).

### Integracja w launcherze — sprawdzone w M2 (2026-12-11, `blop-core::auth`, Drasl 4.0.2)
- Rejestracja: `POST /drasl/api/v3/users` z `playerName = username` (bez `requestApiToken`), potem zwykłe `authenticate`.
  Akceptujemy kod **lub** cały link (`?invite=`).
- Błędy API v3 to `{"message": …}` (400): „Invite not found.” / „Registration requires an invite.” → `auth.invite`,
  „That username is taken.” → `auth.taken`, „Invalid password: must be longer than 8 characters” → `auth.rules`.
  Faktyczna reguła: hasło **≥ 8** bajtów (`MinPasswordLength`); komunikat Drasla jest mylący — tekst w UI powinien mówić „min. 8 znaków”.
- Błędy Yggdrasil: `{"error": "ForbiddenOperationException", "errorMessage": "Invalid credentials. …"}` (403) → `auth.invalid`.
- Token dostępu to JWT (~900 znaków); w logu gry maskowany (`--accessToken ***`).
- Sesja: `validate` (204) → w razie potrzeby `refresh`; odrzucony `refresh` → `auth.expired` (ekran logowania); brak sieci → sesja zostaje, flaga „offline”.
- Adres serwera kont launcher bierze z **podpisanego katalogu** (`authServer`), sesja pamięta go w `account.json`.
- Gra: `-javaagent:<shared>/authlib-injector/authlib-injector-1.2.8.jar=<BaseURL>/authlib-injector` +
  `-Dauthlibinjector.yggdrasil.prefetched=<base64 GET /authlib-injector>`, `--userType mojang` (zgodnie ze spec). W dev Java musi ufać CA Caddy (truststore z `dev.sh ca`).
  authlib-injector 1.2.8 to najnowsze wydanie na GitHubie (stan 2026-12-14).
- Peleryna (`auth/cape.rs`) wymaga tokenu API z `POST /drasl/api/v3/login` — **nie zadziała dla kont powiązanych z OIDC**.

### Serwer gry
- Drasl `doc/usage.md` (4.0.2): vanilla **1.16+** może działać bez agenta przez właściwości `-Dminecraft.api.env=custom`,
  `-Dminecraft.api.{auth,account,profiles,session,services}.host=…`, `-Dminecraft.api.discovery.host=…`; dla pozostałych
  wersji (i Velocity) Drasl zaleca agenta **Loki** (`-javaagent:Loki.jar=<BaseURL>/authlib-injector`). authlib-injector
  działa tak samo (`-javaagent:{jar}={URL}`, README authlib-injector).
- „If `SignPublicKeys = false` … set `enforce-secure-profile=false`” — przy domyślnym `SignPublicKeys = true` Drasl
  wystawia klucze profilu, więc `enforce-secure-profile=false` nie jest ściśle wymagane ⚠️ do weryfikacji na naszym serwerze.
- Sprawdzone w M0 (`server/game/compose.yaml`, itzg Fabric 1.21.4, authlib-injector 1.2.8): `-javaagent:authlib-injector.jar=<BaseURL>/authlib-injector`,
  `online-mode=true`, `enforce-secure-profile=false` — serwer startuje i podpina się pod Drasla.
- Drasl zwraca nagłówek ALI na każdej odpowiedzi (potwierdzone w `main.go`), a authlib-injector za nim podąża — README nie
  wymienia opcji, która by to wyłączała. Serwer gry musi więc móc otworzyć `BaseURL` (HTTPS z zaufanym certyfikatem), nie
  wystarczy wewnętrzny `http://drasl:25585` (zaobserwowane w spike'u 2026-12-12). W dev rozwiązane aliasami sieci Dockera i truststore z lokalnym CA Caddy.

## Wpływ na launcher

- Ekran logowania: „Zaloguj kontem Blop” (login + hasło). Konta powiązane z OIDC mogą użyć **tego samego formularza**,
  wpisując Minecraft Token z panelu Drasl zamiast hasła — bez nowego flow w launcherze (do decyzji, czy wystarczy na F-15).
- Pole logowania może przyjmować nick gracza **lub** nazwę użytkownika (Drasl rozpoznaje oba).
- Rejestracja: pole „kod/link zaproszenia” → `POST /drasl/api/v3/users`; walidacja hasła w UI: ≥ 8 znaków.
- Gracz premium przy rejestracji może „zaimportować” swój nick/UUID (wyzwanie skina) — opcjonalny krok onboardingu
  (wymaga `[[FallbackAPIServers]]` Mojang i `[[RegistrationUsernamePassword.ImportExistingPlayer]]` w configu).
- Funkcje wymagające tokenu API (peleryna, skin przez API v3) nie działają dla kont OIDC — UI musi to obsłużyć.
- authlib-injector jako zależność pobierana przez launcher (wersja i hash w konfiguracji/katalogu VPS).
- Przy aktualizacji Drasla śledzić `API_MAJOR_VERSION` — zmiana ścieżki `/drasl/api/v3` złamie rejestrację i peleryny.

## Otwarte pytania

- [ ] Czy Microsoft Entra (consumers) działa jako `[[RegistrationOIDC]]` w Drasl — z `Issuer` w wersji z GUID tenanta `9188040d-…`? → spike na VPS.
- [x] Jak launcher loguje się do konta powiązanego z OIDC? → Yggdrasil `authenticate` z **Minecraft Tokenem** zamiast hasła (`auth.go`, `doc/usage.md`); API v3 `login` dla takich kont nie działa (2026-12-14).
- [ ] Czy UX „wklej Minecraft Token” jest akceptowalny, czy po MVP potrzebny własny flow OIDC → token (F-15)?
- [x] Rejestracja → **w launcherze**: `POST /drasl/api/v3/users` bez tokenu admina, z `inviteCode` (zweryfikowane w kodzie i **na 4.0.2 w dev-stacku** — S-1 zaliczony) (2026-12-11, [ADR-0008](../01-project/decisions/ADR-0008.md)).
- [ ] Czy import skina premium do Drasl jest możliwy (nie tylko forward)? Dokumentacja opisuje `ForwardSkins` i import gracza (UUID), nie kopiowanie skina — nie znaleziono potwierdzenia.
- [x] `AllowChangingPlayerName` → **`false`**, a nick zmienia serwer Blop z limitem 30 dni ([ADR-0022](../01-project/decisions/ADR-0022.md), 2026-12-23).
  Sprawdzone na 4.0.2: `PATCH /players/{uuid}` `name` zmienia nick (UUID bez zmian, `nameLastChangedAt`); loginu (`username`)
  API nie zmienia; Yggdrasil `authenticate` (`/auth/authenticate`) przyjmuje login i nowy nick, `POST /drasl/api/v3/login`
  tylko login; Drasl nie ma limitu zmian i nie pozwala zająć cudzego loginu ani nicku.
- [ ] `PlayerUUIDGeneration`: zostać przy `random` czy `offline` (te same UUID co na serwerze `online-mode=false`, łatwiejsza migracja światów)?
- [ ] Czy na naszym serwerze gry można włączyć `enforce-secure-profile=true` (Drasl ma `SignPublicKeys = true`)?
- [ ] Konfiguracja serwera gry z authlib-injector/Loki dla Forge 1.12.2 / NeoForge / Fabric.

## Powiązane

- [Konta non-premium](mc-auth-offline.md) — dlaczego Drasl.
- [ADR-0003](../01-project/decisions/ADR-0003.md) — decyzja o modelu kont.
- [Logowanie Microsoft](mc-auth-microsoft.md) — pełny łańcuch MS→Minecraft (inna ścieżka niż OIDC przez Drasl).
- [Serwer VPS](../08-architecture/vps-server.md) — hosting Drasl.
- [Proces uruchamiania](mc-launch-process.md) — `-javaagent` authlib-injector.
