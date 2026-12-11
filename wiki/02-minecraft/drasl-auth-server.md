---
id: drasl-auth-server
title: Drasl — serwer kont Blop (Yggdrasil)
category: minecraft
status: draft
updated: 2026-12-11
depends_on: [mc-auth-offline]
related: [ADR-0003, mc-auth-microsoft, vps-server, mc-launch-process]
sources: [https://github.com/unmojang/drasl, https://github.com/unmojang/drasl/blob/master/doc/configuration.md, https://github.com/unmojang/drasl/blob/master/doc/release-notes.md, https://yushijinhun.github.io/authlib-injector/en/yggdrasil-server-technical-specification.html, https://yushijinhun.github.io/authlib-injector/en/launcher-technical-specification.html, https://github.com/unmojang/drasl/blob/master/api.go, https://github.com/unmojang/drasl/blob/master/main.go, https://github.com/unmojang/drasl/blob/master/doc/usage.md, https://github.com/unmojang/drasl/blob/v4.0.2/doc/configuration.md, https://github.com/unmojang/drasl/blob/v4.0.2/api.go, https://github.com/unmojang/drasl/blob/v4.0.2/user.go, https://github.com/yushijinhun/authlib-injector/blob/develop/README.en.md]
---

# Drasl — serwer kont Blop (Yggdrasil)

> **TL;DR:** Drasl (v4.0.0) to self-hosted serwer kont zgodny z Yggdrasil/authlib-injector. Obsługuje kody
> zaproszeń, logowanie przez dowolnego dostawcę **OIDC** (z łączeniem istniejącego konta) oraz import istniejącego
> gracza premium z zachowaniem UUID (weryfikacja „wyzwaniem skina”). Pozwala to zrealizować „połączenie konta Blop
> z kontem Microsoft” bez zgody Mojang na Minecraft API.

## Kontekst

Wybrany model kont: [ADR-0003](../01-project/decisions/ADR-0003.md) — wszyscy przez konta Blop.
Właściciel chce dodatkowo móc **połączyć konto Blop z kontem Microsoft**, podobnie jak w Modrinth ([R-13](../01-project/requirements.md)),
oraz rejestracji przez **kody zaproszeń** ([R-14](../01-project/requirements.md)).

## Szczegóły

### Kluczowe ustawienia (config TOML, nazwy wg dokumentacji 4.0.0)
| Funkcja | Ustawienia | Uwagi |
|---------|-----------|-------|
| Kody zaproszeń | `RequireInvite` w `[RegistrationUsernamePassword.CreateNewPlayer]`, `[RegistrationOIDC.CreateNewPlayer]`, `ImportExistingPlayer` | Linki zaproszeń generuje admin (`DefaultAdmins`); API zarządza też „invitations” |
| Logowanie OIDC | `[[RegistrationOIDC]]`: `Name`, `Issuer`, `ClientID`, `ClientSecret`/`ClientSecretFile`, `PKCE`, `AllowChoosingPlayerName` | Scope: `openid profile email`; redirect `$BaseURL/web/oidc-callback/$Name` |
| Łączenie konta z OIDC | istniejące konto Drasl można powiązać z ≥1 dostawcą OIDC | Po powiązaniu **logowanie hasłem wyłączone**; Minecraft używa „Minecraft Token” ze strony użytkownika |
| Tylko OIDC | `AllowPasswordLogin = false` | |
| Import gracza premium | `[[ImportExistingPlayer]]` (+ warianty pod Registration*): `FallbackAPIServerNickname`, `RequireSkinVerification` | Zachowuje UUID istniejącego gracza; weryfikacja własności przez ustawienie wskazanego skina |
| Konta Mojang jako fallback | `[[FallbackAPIServers]]` z `DiscoveryMinecraftClientURL = "https://discovery.minecraftservices.com/minecraft/client"` | Nie działa z `enforce-secure-profile=true` ani `SignPublicKeys = true` na 1.21+ |
| Skiny | `ForwardSkins` (domyślnie `true`) | Gdy gracz nie ma skina w Drasl, serwowany jest skin z fallbacku (Mojang) |
| Inne | `DenyUnknownUsers`, `EnableAuthentication` | |

Przestarzałe w 4.0.0: `RegistrationExistingPlayer`, top-level `ImportExistingPlayer`.

### Microsoft jako dostawca OIDC ⚠️ do weryfikacji
Dokumentacja Drasl podaje tylko przykład Kanidm, ale Microsoft identity platform jest dostawcą OIDC
(issuer dla kont osobistych: `https://login.microsoftonline.com/consumers/v2.0` — uwaga na znany problem
z walidacją `issuer` w tenantach `common`/`consumers`). Do tego wystarczy zwykła rejestracja aplikacji w Entra
z zakresami `openid profile email` — **bez** zatwierdzenia przez Mojang (to dotyczy tylko Minecraft Services API).

Uwaga: OIDC Microsoft potwierdza **tożsamość konta Microsoft** (e-mail), a nie posiadanie Minecrafta.
Posiadanie gry i UUID premium potwierdza osobno `ImportExistingPlayer` + `RequireSkinVerification`.

### Integracja z launcherem
- API Yggdrasil: `authenticate`, `refresh`, `validate`, `invalidate` (spec authlib-injector); Drasl udostępnia też
  endpoint authlib-injector pod `/authlib-injector`.
- Launcher pobiera `authlib-injector.jar` i dodaje `-javaagent:authlib-injector.jar=<BaseURL>/authlib-injector` do JVM.
- Drasl ma własne wersjonowane API pod `/drasl/api/v3` (zweryfikowane w `api.go`/`main.go` na `master`, 2026-12-11):
  - `POST /drasl/api/v3/users` — rejestracja **bez tokenu** (`username`, `password`, `inviteCode`, `playerName`, `skinModel`, `skinBase64`, `requestApiToken`); rate limit per IP; kod zaproszenia zużywany,
  - `POST /drasl/api/v3/login` — `{username, password}` → `apiToken` (Bearer); nie dla kont OIDC,
  - `PATCH /drasl/api/v3/players/{uuid}` — skin (`skinBase64`, `skinModel`, `deleteSkin`) przez właściciela,
  - `POST /drasl/api/v3/invites` — tylko admin → `{code, url}`; link www: `/web/registration?invite=<kod>`.
- Ścieżki Yggdrasil: `/authlib-injector/authserver/{authenticate,refresh,validate,invalidate,signout}` (aliasy `/auth/...`).
- **Potwierdzone na Drasl 4.0.2 w dev-stacku (spike S-1, 2026-12-11, `server/seed/smoke.ts`)**: rejestracja bez kodu → 400
  „Registration requires an invite.”; z kodem i bez tokenu → 200 + `apiToken`; ponowne użycie kodu → 400 „Invite not found.”;
  `authenticate` → 200, `validate` → 204, `refresh` → 200 (nowy token); `sessionserver/session/minecraft/join` → 204 i
  `hasJoined` → 200 z profilem; `POST /drasl/api/v3/login` → 200.
- **Pierwszy admin**: przy pustej bazie Drasl wypisuje w logach link z kodem zaproszenia („No users found! Here's an invite URL”);
  rejestracja tym kodem nicku z `DefaultAdmins` daje konto admina (tak robi `server/dev.sh seed`).
- Konfiguracja 4.x: sekcja `[RegistrationUsernamePassword.CreateNewPlayer]` z `Allow` i `RequireInvite`.

### Integracja w launcherze — sprawdzone w M2 (2026-12-11, `blop-core::auth`, Drasl 4.0.2)
- Rejestracja: `POST /drasl/api/v3/users` z `playerName = username`, potem zwykłe `authenticate`. Akceptujemy kod **lub** cały link (`?invite=`).
- Błędy API v3 to `{"message": …}` (400): „Invite not found.” / „Registration requires an invite.” → `auth.invite`,
  „That username is taken.” → `auth.taken`, „Invalid password: must be longer than 8 characters” → `auth.rules` (domyślnie hasło **> 8 znaków**).
- Błędy Yggdrasil: `{"error": "ForbiddenOperationException", "errorMessage": "Invalid credentials. …"}` (403) → `auth.invalid`.
- Token dostępu to JWT (~900 znaków); w logu gry maskowany (`--accessToken ***`).
- Sesja: `validate` (204) → w razie potrzeby `refresh`; odrzucony `refresh` → `auth.expired` (ekran logowania); brak sieci → sesja zostaje, flaga „offline”.
- Adres serwera kont launcher bierze z **podpisanego katalogu** (`authServer`), sesja pamięta go w `account.json`.
- Gra: `-javaagent:<shared>/authlib-injector/authlib-injector-1.2.8.jar=<BaseURL>/authlib-injector` +
  `-Dauthlibinjector.yggdrasil.prefetched=<base64 GET /authlib-injector>`, `--userType mojang`. W dev Java musi ufać CA Caddy (truststore z `dev.sh ca`).

### Serwer gry
authlib-injector na serwerze (MC 1.7.10+), dla vanilla 1.16+ argumenty JVM; alternatywnie Loki (wszystkie wersje).
Sprawdzone w M0 (`server/game/compose.yaml`, itzg Fabric 1.21.4, authlib-injector 1.2.8): `-javaagent:authlib-injector.jar=<BaseURL>/authlib-injector`,
`online-mode=true`, `enforce-secure-profile=false` — serwer startuje i podpina się pod Drasla.
⚠️ Drasl zwraca nagłówek ALI (`X-Authlib-Injector-API-Location`) wskazujący na `BaseURL`, a authlib-injector **zawsze** za nim podąża
(brak opcji wyłączenia) — serwer gry musi więc móc otworzyć `BaseURL` (HTTPS z zaufanym certyfikatem), nie wystarczy wewnętrzny `http://drasl:25585`.
W dev rozwiązane aliasami sieci Dockera i truststore z lokalnym CA Caddy.

## Wpływ na launcher

- Ekran logowania: „Zaloguj kontem Blop” (login + hasło) **oraz** „Zaloguj przez Microsoft” → OIDC w przeglądarce
  przez Drasl. Otwarte: jak launcher otrzyma token Yggdrasil po logowaniu OIDC (Minecraft Token z panelu? własny flow?).
- Rejestracja: pole „kod/link zaproszenia” → rejestracja przez API Drasl lub stronę www Drasl.
- Gracz premium przy rejestracji może „zaimportować” swój nick/UUID (wyzwanie skina) — opcjonalny krok onboardingu.
- authlib-injector jako zależność pobierana przez launcher (wersja i hash w konfiguracji/katalogu VPS).

## Otwarte pytania

- [ ] Czy Microsoft Entra (consumers) działa jako `[[RegistrationOIDC]]` w Drasl (walidacja issuer)? → spike na VPS.
- [ ] Jak launcher loguje się do konta powiązanego z OIDC (hasło wyłączone; `POST /drasl/api/v3/login` nie działa dla kont OIDC) — po MVP, przy F-15.
- [x] Rejestracja → **w launcherze**: `POST /drasl/api/v3/users` bez tokenu admina, z `inviteCode` (zweryfikowane w kodzie `master` i **na 4.0.2 w dev-stacku** — S-1 zaliczony) (2026-12-11, [ADR-0008](../01-project/decisions/ADR-0008.md)).
- [ ] Czy import skina premium do Drasl jest możliwy (nie tylko forward)?
- [ ] Konfiguracja serwera gry z authlib-injector dla Forge 1.12.2 / NeoForge / Fabric.

## Powiązane

- [Konta non-premium](mc-auth-offline.md) — dlaczego Drasl.
- [ADR-0003](../01-project/decisions/ADR-0003.md) — decyzja o modelu kont.
- [Logowanie Microsoft](mc-auth-microsoft.md) — pełny łańcuch MS→Minecraft (inna ścieżka niż OIDC przez Drasl).
- [Serwer VPS](../08-architecture/vps-server.md) — hosting Drasl.
- [Proces uruchamiania](mc-launch-process.md) — `-javaagent` authlib-injector.
