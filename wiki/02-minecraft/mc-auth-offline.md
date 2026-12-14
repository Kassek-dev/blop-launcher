---
id: mc-auth-offline
title: Konta non-premium (offline)
category: minecraft
status: verified
updated: 2026-12-14
depends_on: []
related: [drasl-auth-server, ADR-0003, mc-auth-microsoft, mc-launch-process, vps-server]
sources: [https://minecraft.wiki/w/Server.properties, https://github.com/unmojang/drasl/blob/v4.0.2/model.go, https://github.com/unmojang/drasl/blob/v4.0.2/doc/configuration.md, https://github.com/unmojang/drasl/blob/v4.0.2/doc/usage.md, https://wikivg.booky.dev/Launching_the_game, https://yushijinhun.github.io/authlib-injector/en/launcher-technical-specification.html]
---

# Konta non-premium (offline)

> **TL;DR:** Konto offline to tylko nick + UUID v3 wyliczony z `"OfflinePlayer:" + nick`; gra uruchamia się bez
> uwierzytelnienia. Na serwerze wymaga `online-mode=false`, co otwiera ryzyko podszywania — dlatego Blop używa kont
> Drasl + authlib-injector, a czysty tryb offline zostaje tylko do developmentu.

## Kontekst

Realizuje [R-03](../01-project/requirements.md). Część znajomych nie ma kupionej gry; launcher ma im
umożliwić grę w paczki i na serwerze właściciela.

## Szczegóły

### Po stronie launchera
- **UUID offline**: MD5 z `"OfflinePlayer:" + nick` (UTF-8), potem bity wersji = 3 i wariantu IETF — dokładnie jak
  `java.util.UUID.nameUUIDFromBytes` (tak implementuje to `OfflineUUID()` w Drasl `model.go`, z odwołaniem do kodu JDK).
  Ten sam UUID wyliczy serwer w trybie offline. Wielkość liter nicku zmienia UUID (`Steve` ≠ `steve`).
  W `blop-core` to `Account::offline` (`launch/mod.rs`, test zgodności dla „Steve”).
- **`${user_type}`**: znane wartości `msa` (konto Microsoft), `mojang` (Yggdrasil — też authlib-injector, zgodnie ze spec),
  `legacy` (stara autoryzacja sprzed 1.6). Żadne źródło nie określa wartości dla trybu offline — `legacy` (używane w
  `blop-core`) to konwencja launcherów ⚠️ do weryfikacji, gra jej nie waliduje w singleplayerze.
- `${auth_access_token}`: w trybie offline dowolny niepusty ciąg (gra nie łączy się z serwerem sesji) ⚠️ brak źródła
  pierwotnego, potwierdzone praktyką (dev w `blop-core`); `${auth_xuid}` pusty (opcjonalny, tylko telemetria).
- Walidacja nicku: 3–16 znaków `[A-Za-z0-9_]` — zgodne z regułami nazw kont Java, ale oficjalny artykuł pomocy Mojang nie
  został odczytany ⚠️ do weryfikacji.
- Singleplayer działa normalnie; multiplayer tylko na serwerach z `online-mode=false`.

### Po stronie serwera gry (opcje zabezpieczenia)
- `online-mode` (domyślnie `true`): sprawdza graczy w bazie kont; minecraft.wiki ostrzega, że przy `false` „hackers with fake
  accounts can connect” — taki serwer to serwer „cracked”.
- `enforce-secure-profile` (domyślnie `true`): wpuszcza tylko graczy z kluczem publicznym podpisanym przez Mojang; przy
  `false` czat tych graczy jest niepodpisany (nie do zgłoszenia), klient pokazuje ostrzeżenie. Gracze offline nie mają
  podpisanego klucza, więc wymaga `false`.

| Opcja | Opis | Uwagi |
|-------|------|-------|
| Plugin/mod logowania (`/register`, `/login`) | np. EasyAuth (Fabric), AuthMe (Bukkit) | Proste; premium też musi się logować, chyba że mod rozpoznaje premium |
| Własny serwer Yggdrasil + authlib-injector | np. **Drasl** (self-hosted) na VPS; launcher dodaje `-javaagent:authlib-injector.jar=<url>` | Prawdziwe konta z hasłem i skinami dla offline; serwer gry zostaje w `online-mode=true` |
| Whitelist + zaufanie | tylko lista nicków | Brak realnej ochrony przed podszyciem |

Drasl może nadawać nowym graczom UUID offline (`PlayerUUIDGeneration = "offline"`, domyślnie `"random"`) i zwraca w API
`offlineUuid` każdego gracza — przydatne przy migracji świata z serwera `online-mode=false`.

## Wpływ na launcher

- **Wybrano Drasl** ([R-11](../01-project/requirements.md), [ADR-0003](../01-project/decisions/ADR-0003.md)): konto Blop
  (login + hasło) zamiast samego nicku; launcher loguje się do Drasl (Yggdrasil `authenticate`/`refresh`), dodaje
  `-javaagent:authlib-injector.jar=<BaseURL>/authlib-injector` i `--userType mojang`. Serwer gry działa w `online-mode=true`
  z authlib-injector wskazującym na Drasl — **potwierdzone w M0/M2** (zob. [drasl-auth-server](drasl-auth-server.md)).
- Czyste konto offline (sam nick, `Account::offline`) istnieje w `blop-core` tylko do developmentu; czy zostanie jako tryb
  awaryjny/singleplayer — do decyzji.
- Paczka może deklarować wymagany tryb kont (np. serwer tylko dla premium).

## Otwarte pytania

- [x] Jakie zabezpieczenie preferujemy? → **własny serwer kont Drasl** na VPS + authlib-injector ([R-11](../01-project/requirements.md), 2026-12-11).
- [x] Czy premium gracze też logują się przez Drasl? → **tak, wszyscy przez konta Blop** ([ADR-0003](../01-project/decisions/ADR-0003.md), 2026-12-11).
- [ ] Import skina z konta Mojang do konta Blop — Drasl ma `ForwardSkins` (serwuje skin z Mojang, gdy gracz nie ma własnego) i import gracza z UUID; kopiowania skina nie znaleziono w dokumentacji ⚠️
- [x] Rejestracja kont Blop? → **kody zaproszeń** ([R-14](../01-project/requirements.md), 2026-12-11) — Drasl: `RequireInvite`, zob. [drasl-auth-server](drasl-auth-server.md).
- [ ] Czy gracze offline mają mieć skiny?
- [ ] Czy tryb czysto offline (sam nick) ma trafić do UI jako tryb awaryjny dla singleplayera, gdy Drasl jest niedostępny?
- [ ] Ograniczenia prawne/EULA — właściciel świadomie akceptuje model non-premium w prywatnej grupie.

## Powiązane

- [Drasl](drasl-auth-server.md) — wybrany serwer kont dla graczy bez premium.
- [ADR-0003](../01-project/decisions/ADR-0003.md) — model kont Blop.
- [Konto Microsoft](mc-auth-microsoft.md) — ścieżka premium.
- [Proces uruchamiania](mc-launch-process.md) — placeholdery dla offline.
- [Serwer VPS](../08-architecture/vps-server.md) — miejsce na serwer Yggdrasil.
