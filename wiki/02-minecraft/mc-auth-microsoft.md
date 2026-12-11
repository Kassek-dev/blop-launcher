---
id: mc-auth-microsoft
title: Logowanie kontem Microsoft (premium)
category: minecraft
status: draft
updated: 2026-12-11
depends_on: []
related: [ADR-0003, drasl-auth-server, mc-auth-offline, mc-launch-process]
sources: [https://minecraft.wiki/w/Microsoft_authentication, https://learn.microsoft.com/en-us/entra/identity-platform/v2-oauth2-device-code]
---

# Logowanie kontem Microsoft (premium)

> **TL;DR:** Łańcuch: OAuth Microsoft → Xbox Live → XSTS → Minecraft Services → sprawdzenie posiadania gry →
> profil. Wymaga własnej aplikacji w Azure **zatwierdzonej przez Mojang** do korzystania z API Minecrafta.

## Kontekst

Realizuje [R-02](../01-project/requirements.md). Bez tego gracze premium nie wejdą na serwery w trybie
`online-mode=true` ani nie będą mieli skinów.

## Szczegóły

### Kroki
1. **OAuth 2.0 (Microsoft identity platform)** — tenant `consumers`, scope `XboxLive.signin offline_access`.
   Warianty: *authorization code + PKCE* z redirectem na `http://localhost:<port>` (przeglądarka systemowa)
   albo *device code flow* (kod do wpisania na microsoft.com/link). Wynik: `access_token`, `refresh_token`.
2. **Xbox Live**: `POST https://user.auth.xboxlive.com/user/authenticate`
   `{ Properties: { AuthMethod: "RPS", SiteName: "user.auth.xboxlive.com", RpsTicket: "d=<ms_access_token>" }, RelyingParty: "http://auth.xboxlive.com", TokenType: "JWT" }`
   → `Token`, `DisplayClaims.xui[0].uhs`.
3. **XSTS**: `POST https://xsts.auth.xboxlive.com/xsts/authorize`
   `{ Properties: { SandboxId: "RETAIL", UserTokens: [<xbl_token>] }, RelyingParty: "rp://api.minecraftservices.com/", TokenType: "JWT" }`
   Błędy `XErr`: `2148916233` brak konta Xbox, `2148916235` region niedostępny, `2148916238` konto dziecka (wymaga rodziny).
4. **Minecraft**: `POST https://api.minecraftservices.com/authentication/login_with_xbox`
   `{ identityToken: "XBL3.0 x=<uhs>;<xsts_token>" }` → `access_token` (ważny ~24h).
5. **Posiadanie gry**: `GET https://api.minecraftservices.com/entitlements/mcstore` (Bearer).
   Uwaga: konta z Game Pass mogą wymagać dodatkowej obsługi ⚠️ do weryfikacji.
6. **Profil**: `GET https://api.minecraftservices.com/minecraft/profile` → `id` (UUID), `name`, `skins`, `capes`.
   404 = konto bez gry / bez utworzonego profilu.

### Rejestracja aplikacji
- Rejestracja w **Microsoft Entra (Azure) App registrations**: typ „Personal Microsoft accounts only”,
  public client (bez sekretu), redirect `http://localhost` dla aplikacji desktop.
- **Nowe client ID muszą zostać zatwierdzone przez Mojang** (formularz review), inaczej krok 4 zwraca 403.
  ⚠️ do weryfikacji aktualnej procedury — to potencjalnie **najdłuższy element na ścieżce krytycznej**, warto złożyć wniosek wcześnie.

## Wpływ na launcher

- Odświeżanie: przechowuj `refresh_token` MS; przy starcie gry odnawiaj cały łańcuch, jeśli token MC wygasł.
- Przechowywanie tokenów w magazynie systemowym (Windows Credential Manager / Keychain / Secret Service).
- Obsługa wielu kont i przełączania (do decyzji).
- Czytelne komunikaty dla błędów XErr (to częste problemy znajomych).

## Otwarte pytania

- [x] Czy pełny łańcuch MS→Minecraft jest potrzebny? → właściciel chce **połączenia konta Blop z Microsoft** (jak Modrinth, [R-13](../01-project/requirements.md)), co realizuje OIDC w Drasl — zob. [drasl-auth-server](drasl-auth-server.md). Pełny łańcuch z tej strony (i zgoda Mojang) potrzebny tylko, jeśli chcemy grać na obcych serwerach premium — obecnie poza zakresem ([R-16](../01-project/requirements.md)).
- [ ] Kto rejestruje aplikację Azure (konto właściciela) i kiedy składamy wniosek do Mojang?
- [ ] Auth code + localhost czy device code? (rekomendacja: auth code w przeglądarce systemowej, device code jako fallback)

## Powiązane

- [ADR-0003](../01-project/decisions/ADR-0003.md) — model kont Blop; ta ścieżka obecnie poza zakresem.
- [Drasl](drasl-auth-server.md) — „połącz z Microsoft” przez OIDC zamiast pełnego łańcucha.
- [Konto offline](mc-auth-offline.md) — alternatywa dla graczy bez premium.
- [Proces uruchamiania](mc-launch-process.md) — gdzie trafiają token, UUID i XUID.
