---
id: mc-auth-microsoft
title: Logowanie kontem Microsoft (premium)
category: minecraft
status: verified
updated: 2026-12-14
depends_on: []
related: [ADR-0003, drasl-auth-server, mc-auth-offline, mc-launch-process]
sources: [https://minecraft.wiki/w/Microsoft_authentication, https://learn.microsoft.com/en-us/entra/identity-platform/v2-oauth2-device-code, https://learn.microsoft.com/en-us/entra/identity-platform/v2-oauth2-auth-code-flow, https://wikivg.booky.dev/Launching_the_game]
---

# Logowanie kontem Microsoft (premium)

> **TL;DR:** Łańcuch: OAuth Microsoft → Xbox Live → XSTS → Minecraft Services → sprawdzenie posiadania gry →
> profil. Aplikacje Entra utworzone po maju 2023 muszą zostać **ręcznie zatwierdzone przez Mojang**
> (formularz `aka.ms/mce-reviewappid`), zanim dostaną token Minecrafta.

## Kontekst

Realizuje [R-02](../01-project/requirements.md). Bez tego gracze premium nie wejdą na serwery w trybie
`online-mode=true` ani nie będą mieli skinów. W modelu [ADR-0003](../01-project/decisions/ADR-0003.md) ta ścieżka jest
obecnie poza zakresem — „połącz z Microsoft” realizuje OIDC w [Drasl](drasl-auth-server.md).

## Szczegóły

### Kroki (wg minecraft.wiki „Microsoft authentication”)
1. **OAuth 2.0 (Microsoft identity platform)** — tenant **`consumers`** (minecraft.wiki: tenant ID organizacji lub `common`
   „will just give errors”; konta Entra ID nie zalogują się tą drogą). Scope musi zawierać `XboxLive.signin`
   (bez niego kolejny krok kończy się niejasnym błędem); `offline_access` jest potrzebne, by dostać `refresh_token`
   (dokumentacja Microsoft: refresh token „only provided if `offline_access` scope was requested”). Sekret klienta niepotrzebny.
   Warianty:
   - *authorization code + PKCE* — Microsoft dla aplikacji natywnych z przeglądarką systemową zaleca redirect `http://localhost`;
     PKCE (`S256`) rekomendowane dla wszystkich klientów; klient publiczny nie może używać sekretu,
   - *device code flow* — prostszy dla aplikacji bez przeglądarki (kod do wpisania na stronie Microsoft).
   Wynik: `access_token`, `refresh_token`. Refresh tokeny aplikacji natywnych nie mają określonego czasu życia, mogą wygasnąć
   lub zostać unieważnione — trzeba to obsłużyć; po odświeżeniu zastępujemy stary refresh token nowym.
2. **Xbox Live**: `POST https://user.auth.xboxlive.com/user/authenticate` (nagłówek `Content-Type: application/json` wymagany, inaczej 400)
   `{ Properties: { AuthMethod: "RPS", SiteName: "user.auth.xboxlive.com", RpsTicket: "d=<ms_access_token>" }, RelyingParty: "http://auth.xboxlive.com", TokenType: "JWT" }`
   → `Token`, `NotAfter`, `DisplayClaims.xui[0].uhs`. Prefiks `d=` jest wymagany.
3. **XSTS**: `POST https://xsts.auth.xboxlive.com/xsts/authorize`
   `{ Properties: { SandboxId: "RETAIL", UserTokens: [<xbl_token>] }, RelyingParty: "rp://api.minecraftservices.com/", TokenType: "JWT" }`
   Błędy (401, pole `XErr`):

   | XErr | Znaczenie |
   |------|-----------|
   | `2148916227` | konto zbanowane w Xbox |
   | `2148916233` | brak konta Xbox — trzeba je założyć |
   | `2148916235` | kraj, w którym Xbox Live jest niedostępny |
   | `2148916236` / `2148916237` | wymagana weryfikacja pełnoletności (Korea Płd.) / znaczenie nieopisane |
   | `2148916238` | konto dziecka (<18) — musi zostać dodane do rodziny przez dorosłego |
   | `2148916262` | nieprawidłowe żądanie (np. wygasły token XBL) |
4. **Minecraft**: `POST https://api.minecraftservices.com/authentication/login_with_xbox`
   `{ identityToken: "XBL3.0 x=<uhs>;<xsts_token>" }` → `username` (to **nie** UUID), `access_token` (JWT), `token_type: Bearer`,
   `expires_in: 86400` (24 h).
5. **Posiadanie gry**: `GET https://api.minecraftservices.com/entitlements/mcstore` (`Authorization: Bearer …`).
   Posiadanie: `items` zawiera m.in. `product_minecraft`, `game_minecraft`; brak gry → pusta lista. Odpowiedź jest podpisana
   (JWT, klucz publiczny Mojang).
   **Game Pass**: pojawiają się uprawnienia typu `product_game_pass_pc`; użytkownik Game Pass, który ani razu nie zalogował się
   do oficjalnego launchera po aktywacji, **nie ma profilu** — musi to zrobić raz. Wniosek: o możliwości gry lepiej
   decydować po kroku 6 (profil), nie tylko po `mcstore`.
6. **Profil**: `GET https://api.minecraftservices.com/minecraft/profile` → `id` (UUID), `name`, `skins`, `capes`.
   Brak profilu → `{"error": "NOT_FOUND", "path": "/minecraft/profile"}` (status 404 — implikowany, nie podany wprost).

### Parametry uruchomienia
- `${auth_access_token}` = token z kroku 4, `${user_type}` = `msa`; `${auth_xuid}` = `signerId` z JWT `mcstore`
  (opcjonalne, telemetria); `${clientid}` opcjonalne (źródło: archiwum wiki.vg „Launching the game”).

### Rejestracja aplikacji
- Rejestracja w **Microsoft Entra App registrations**: konta osobiste Microsoft, klient publiczny (bez sekretu),
  redirect `http://localhost` dla aplikacji desktop (zgodnie z dokumentacją Microsoft dla przeglądarki systemowej).
- **Zatwierdzenie przez Mojang**: aplikacje Entra utworzone po maju 2023 muszą złożyć wniosek przez
  `https://aka.ms/mce-reviewappid`; Mojang ręcznie przegląda i zatwierdza aplikację, zanim XSTS da się wymienić na token
  Minecrafta (minecraft.wiki). Dokładna treść błędu dla niezatwierdzonej aplikacji (społeczność podaje 403) oraz czas
  oczekiwania — ⚠️ do weryfikacji (oficjalny artykuł pomocy Mojang był niedostępny przy researchu).
  To potencjalnie **najdłuższy element na ścieżce krytycznej**, jeśli ta ścieżka wróci do zakresu.

## Wpływ na launcher

- Odświeżanie: przechowuj `refresh_token` MS (wymaga `offline_access`); token Minecrafta żyje 24 h — przy starcie gry,
  jeśli wygasł, odnawiaj cały łańcuch (MS refresh → XBL → XSTS → MC). Zawsze zapisuj nowy `refresh_token` z odpowiedzi.
- Przechowywanie tokenów w magazynie systemowym (Windows Credential Manager / Secret Service).
- Obsługa wielu kont i przełączania (do decyzji).
- Czytelne komunikaty dla błędów XErr (tabela wyżej) i dla Game Pass bez profilu („zaloguj się raz w oficjalnym launcherze”).
- `--userType msa` dla kont Microsoft (konta Blop/Drasl używają `mojang`).
- Nie dotyczy MVP: w [ADR-0003](../01-project/decisions/ADR-0003.md) konta premium idą przez Drasl; ten łańcuch byłby potrzebny
  tylko do gry na obcych serwerach premium.

## Otwarte pytania

- [x] Czy pełny łańcuch MS→Minecraft jest potrzebny? → właściciel chce **połączenia konta Blop z Microsoft** (jak Modrinth, [R-13](../01-project/requirements.md)), co realizuje OIDC w Drasl — zob. [drasl-auth-server](drasl-auth-server.md). Pełny łańcuch z tej strony (i zgoda Mojang) potrzebny tylko, jeśli chcemy grać na obcych serwerach premium — obecnie poza zakresem ([R-16](../01-project/requirements.md)).
- [ ] Kto rejestruje aplikację Azure (konto właściciela) i kiedy składamy wniosek do Mojang (`aka.ms/mce-reviewappid`), jeśli ścieżka wróci do zakresu?
- [ ] Auth code + localhost czy device code? (rekomendacja: auth code + PKCE w przeglądarce systemowej, device code jako fallback)
- [ ] Ile trwa przegląd Mojang i jakie są kryteria — brak oficjalnej informacji.

## Powiązane

- [ADR-0003](../01-project/decisions/ADR-0003.md) — model kont Blop; ta ścieżka obecnie poza zakresem.
- [Drasl](drasl-auth-server.md) — „połącz z Microsoft” przez OIDC zamiast pełnego łańcucha.
- [Konto offline](mc-auth-offline.md) — alternatywa dla graczy bez premium.
- [Proces uruchamiania](mc-launch-process.md) — gdzie trafiają token, UUID i XUID.
