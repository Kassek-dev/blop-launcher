---
id: mc-auth-offline
title: Konta non-premium (offline)
category: minecraft
status: draft
updated: 2026-12-11
depends_on: []
related: [mc-auth-microsoft, mc-launch-process, vps-server]
sources: [https://minecraft.wiki/w/Server.properties]
---

# Konta non-premium (offline)

> **TL;DR:** Konto offline to tylko nick + UUID wyliczony z nicku; gra uruchamia się bez uwierzytelnienia.
> Na serwerze wymaga `online-mode=false`, co otwiera ryzyko podszywania — trzeba to zabezpieczyć po stronie serwera.

## Kontekst

Realizuje [R-03](../01-project/requirements.md). Część znajomych nie ma kupionej gry; launcher ma im
umożliwić grę w paczki i na serwerze właściciela.

## Szczegóły

### Po stronie launchera
- UUID offline: `UUID v3` z `"OfflinePlayer:" + nick` (jak `UUID.nameUUIDFromBytes` w Javie) — ten sam,
  który wyliczy serwer w trybie offline.
- `auth_access_token`: dowolny niepusty string; `user_type`: `legacy` ⚠️ do weryfikacji; `auth_xuid` pusty.
- Walidacja nicku: 3–16 znaków `[A-Za-z0-9_]`.
- Singleplayer działa normalnie; multiplayer tylko na serwerach z `online-mode=false`.

### Po stronie serwera gry (opcje zabezpieczenia)
| Opcja | Opis | Uwagi |
|-------|------|-------|
| Plugin/mod logowania (`/register`, `/login`) | np. EasyAuth (Fabric), AuthMe (Bukkit) | Proste; premium też musi się logować, chyba że mod rozpoznaje premium |
| Własny serwer Yggdrasil + authlib-injector | np. **Drasl** (self-hosted) na VPS; launcher dodaje `-javaagent:authlib-injector.jar=<url>` | Prawdziwe konta z hasłem i skinami dla offline; wymaga utrzymania usługi |
| Whitelist + zaufanie | tylko lista nicków | Brak realnej ochrony przed podszyciem |

Dodatkowo: `enforce-secure-profile=false` na serwerze, gdy łączą się gracze offline.

## Wpływ na launcher

- Ekran logowania z dwiema ścieżkami: „Zaloguj przez Microsoft” / „Graj bez konta premium (nick)”.
- Jeśli wybierzemy Yggdrasil (Drasl): konto Blop z hasłem zamiast samego nicku; launcher wstrzykuje authlib-injector.
- Paczka może deklarować wymagany tryb kont (np. serwer tylko dla premium).

## Otwarte pytania

- [ ] Czy serwer gry właściciela działa w `online-mode=false`? Jakie zabezpieczenie preferujemy?
- [ ] Czy gracze offline mają mieć skiny?
- [ ] Ograniczenia prawne/EULA — właściciel świadomie akceptuje model non-premium w prywatnej grupie.

## Powiązane

- [Konto Microsoft](mc-auth-microsoft.md) — ścieżka premium.
- [Proces uruchamiania](mc-launch-process.md) — placeholdery dla offline.
- [Serwer VPS](../08-architecture/vps-server.md) — miejsce na ewentualny serwer Yggdrasil.
