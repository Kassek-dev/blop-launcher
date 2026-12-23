---
id: admin-panel
title: Panel www admina (blop-panel, blop-agent)
category: architecture
status: draft
updated: 2026-12-23
depends_on: [ADR-0019, ADR-0020, blopctl]
related: [vps-server, game-server, ci-release, deployment, design-system]
sources: [server/blopctl/src/panel/mod.rs, server/blopctl/src/panel/heads.rs, server/panel/src/views/ModBrowser.svelte, server/blopctl/src/agent.rs, server/blopctl/src/audit.rs, server/blopctl/src/service.rs, server/blopctl/src/render.rs, server/panel/src/App.svelte, server/scripts/panel-smoke.py]
---

# Panel www admina (blop-panel, blop-agent)

> **TL;DR:** `https://admin.<domena>` (0.9.0, F-48). Caddy → gniazdo unixowe → `blopctl panel serve` (axum, uid 1000)
> → dla operacji roota gniazdo `/run/blop/agent.sock` → `blopctl agent` (root, zamknięta lista operacji). Logowanie:
> hasło z Drasla + TOTP. Strona `server/panel/` (Svelte 5) jest wbudowana w binarkę. Dane: SQLite
> `/var/lib/blop/panel/`, dziennik `/var/lib/blop/audit/RRRR-MM.jsonl`. Włączanie: `sudo blopctl panel enable`.

## Kontekst

Decyzje: [ADR-0019](../01-project/decisions/ADR-0019.md) (zakres), [ADR-0020](../01-project/decisions/ADR-0020.md)
(architektura, z sekcją zmian przy implementacji). Makieta: `wiki/05-design/mockups/v5-admin-panel/`.
Ta strona opisuje to, co powstało w kodzie.

## Szczegóły

### Procesy i droga zapytania

```
przeglądarka ──HTTPS──▶ Caddy (kontener, sites/admin.caddy)
                         │  header_up X-Real-IP {client_ip}
                         ▼
     /var/lib/blop/panel-sock/panel.sock  (montowane w Caddy jako /run/blop-panel)
                         ▼
   blop-panel.service: blopctl panel serve   (User=1000, NoNewPrivileges, ProtectSystem=strict)
     ├─ pliki paczek, galerie, configi: bezpośrednio (crate::pack::panel, crate::gallery)
     ├─ Drasl /login (sprawdzenie hasła): loopback network.api
     └─ operacje roota: JSON-line ▶ /run/blop/agent.sock
                         ▼
   blop-agent.service: blopctl agent   (root, RuntimeDirectory=blop, SO_PEERCRED = uid 1000)
     status, doctor, service.restart, backup.list/create, games, game.command/logs/backup/stop/watch,
     users, invites, invite.create/revoke, user.ban/unban/delete/password, hub (lista komend cli.ts), job
```

- Długie operacje (kopia, restart, kopia świata) agent zwraca jako zadanie; panel odpytuje `/api/jobs/{id}`.
- `panel.listen` (adres loopback w `blop.toml`) tylko do pracy nad stroną: `npm run dev` w `server/panel` przekazuje
  `/api` na `127.0.0.1:8490`.

### Pliki

| Ścieżka | Właściciel | Co |
|---------|-----------|-----|
| `/var/lib/blop/panel/panel.sqlite` | 1000 | sesje (skrót tokenu), próby logowania, TOTP + kody zapasowe, próbki wykresów |
| `/var/lib/blop/audit/RRRR-MM.jsonl` | 1000 | dziennik działań (panel, terminal, system); `O_NOFOLLOW`, bez twardych dowiązań |
| `/var/lib/blop/panel-sock/panel.sock` | 1000, 0660 | gniazdo panelu (poza `panel/`, żeby `tar` kopii go nie dotykał) |
| `/var/lib/blop/caddy/sites/admin.caddy` | root | blok Caddy, tylko gdy `panel.enabled` |
| `/run/blop/agent.sock` | root:1000, 0660 | gniazdo agenta |
| `/etc/systemd/system/blop-{panel,agent}.service` | root | jednostki, włączane przez `config apply` gdy `panel.enabled` |

`panel/` i `audit/` są w kopii zapasowej; `restore` czyści sesje (TOTP zostaje) i na czas rozpakowania zatrzymuje
`blop-panel`.

### Bezpieczeństwo

- Sesja `__Host-blop_panel` (`Secure`, `HttpOnly`, `SameSite=Strict`): 12 h, 1 h bezczynności; co 10 min ponowne
  sprawdzenie, czy konto nadal jest adminem — gdy agent nie odpowiada, sesja działa najwyżej godzinę.
- 5 nieudanych prób na adres albo nick → 15 min blokady. Zapisy (nie-GET) tylko z `Origin` = `Host`.
- Nagłówki bezpieczeństwa (CSP `default-src 'self'`, obrazy też z `cdn.modrinth.com`) na każdej odpowiedzi.
- Adres klienta: tylko `X-Real-IP` i tylko z gniazda/loopback (Caddy nadpisuje go zawsze).
- Panel nie zmienia hasła admina ani kont chronionych; wydanie paczki i usunięcie konta wymagają hasła.
- Wgrywanie: zip configów max 64 MB / 2000 plików, liczone faktycznie rozpakowane bajty, wszystko albo nic; pliki
  `.jar` odrzucane w configach (mody idą przez „Wgraj plik”). Plik moda: max 256 MB, nazwa sprawdzana
  (`commands::check_file_name`: jeden segment, `.jar`/`.zip`, bez nazw urządzeń Windows).

### Strona

`server/panel/` — Svelte 5 + Vite, tokeny i komponenty launchera (`app/src/lib/design/`, ikona paczki
`app/src/lib/components/PackIcon.svelte` wprost z launchera), trasy w `#/…`: pulpit, gracze, `#/paczki` (kafelki) →
`#/paczki/<id>/<zakładka>` (zawartosc, dodaj, configi, wydania, ustawienia) i `…/wydanie`, treści, serwery gry, serwer,
dziennik.

Od 0.9.1 (uwagi właściciela 2026-12-14):
- **Dodaj mody** — przeglądarka Modrinth: `GET /api/packs/{id}/search?type=&categories=&sort=&offset=&q=` (pusta fraza =
  najpopularniejsze; loader w filtrze tylko dla modów — resourcepacki i shadery go nie mają) i `GET /api/modrinth/categories`
  (kategorie Modrinth wg typu i grupy, pamiętane 1 h).
- **Nowa paczka** — `GET /api/versions`: wydania Minecrafta z manifestu Mojanga i, osobno dla Fabric/NeoForge/Forge,
  te, które loader ma (pamiętane 1 h); strona pokazuje tylko loadery dla wybranej wersji.
- **Usuń paczkę** — `POST /api/packs/{id}/delete` z hasłem (jak wydanie), odmowa przy serwerze gry paczki na tej
  maszynie; to samo co `blopctl pack delete`: katalog podpisany bez paczki (i bez przypiętych do niej ogłoszeń),
  `packs-src/<id>` i `public/packs/<id>` przeniesione do `packs-src/.removed/<id>-<czas>/` z `removed.json` (wpis katalogu,
  data). Archiwum 30 dni (`removed::KEEP_DAYS`, czyszczone przy liście/usuwaniu/przywracaniu), **poza kopią zapasową**
  (`tar --exclude`). `GET /api/removed-packs`, `POST …/{name}/restore` (pliki + wpis katalogu z powrotem, bez wydania),
  `GET …/{name}/zip` (źródła). CLI: `pack removed`, `pack restore`.
- **Ikony modów** (od 1.0.0) — `GET /api/packs/{id}/mod-icons`: ikona i nazwa projektów Modrinth wg klucza moda, pamiętane
  1 h; osobno od `GET /api/packs/{id}`, żeby strona paczki działała bez Modrinth.
- **Pliki modów** (od 1.0.5, [ADR-0021](../01-project/decisions/ADR-0021.md)) — `POST /api/packs/{id}/mod-file?name=…[&optional=&off=&side=]`
  i `PUT …/mod-file?key=…&name=…` (treść = bajty pliku): „Wgraj plik…” i upuszczanie na listę w zakładce Zawartość,
  „Podmień plik…” w oknie „Zmień…”. Odpowiedź `{key, name, warnings}` (np. plik dla innego loadera); `GET /api/packs/{id}`
  podaje `file` przy modach z serwera, a „Gdzie” ma opcję „Według pliku moda” (Fabric `environment`).
- **Modpacki** (od 1.0.5, F-65) — `GET /api/modrinth/modpacks?q=&mc=&loader=&categories=&sort=&offset=`,
  `GET /api/modrinth/modpacks/{projekt}` (opis, galeria, wersje dla Fabric/NeoForge/Forge),
  `GET /api/modrinth/modpack-preview?slug=&version=` (pobiera `.mrpack` i liczy, co import weźmie, wgra na serwer,
  pominie); strona `#/modpacki`, import przez `POST /api/packs/import?slug=<slug>@<wersja>`.
- **Propozycje** (od 1.0.5, F-64) — `GET /api/proposals/{nr}` zamienia zip configów na listę plików (podgląd tekstu do
  64 KB, razem do 1 MB) i dokłada różnice z paczką serwera (`pack.basedOn` → migawka `releases/<wersja>.lock.json`);
  `GET /api/proposals/{nr}/check` — które wersje zniknęły z Modrinth (`/v2/versions?ids=`).
- **Nick gracza** (od 1.0.5, F-66, [ADR-0022](../01-project/decisions/ADR-0022.md)) — `POST /api/players/{login}/rename`
  `{name}` → operacja agenta `user.rename`; `GET /api/players` dokłada `playerId` i `names` (historia z huba, `cli.ts names`).
- **Ikona** (F-49) — `PUT /api/packs/{id}/icon-item` → `pack.toml` `icon_item` → katalog `iconItem`.
- **Główki** — `GET /api/head/{nick}`: nick → id → tekstury z Drasla przez loopback (`network.api`), z adresu tekstury
  brana tylko ścieżka `…/texture/skin/…`; PNG 64×64/64×32, pamiętane 10 min; bez skina 204 i domyślna główka. PWA (manifest + service worker
bez cache dla `/api`). `build.rs` w `blopctl` wbudowuje `server/panel/dist` (`include_dir`, cfg `panel_dist`);
z `BLOPCTL_REQUIRE_PANEL=1` (CI, wydanie) brak `dist` przerywa budowę.

### Testy

- `cargo test` (`src/panel/tests.rs`): logowanie, TOTP, blokady, Origin, sesje — z udawanym Draslem.
- `npm run check && npm test` w `server/panel`.
- Podgląd w przeglądarce: `python3 server/scripts/panel-local.py` (po `npm run build` i `cargo build`) — atrapa Drasla, prawdziwy
  Modrinth, dane w folderze tymczasowym; bez agenta, więc gracze i serwery gry są puste.
- CI (`blopctl` job, runner z systemd): `panel enable`, jednostki aktywne, `server/scripts/panel-smoke.py` przez
  prawdziwy Caddy z lokalnym CA (strona, złe hasło, obcy Origin, TOTP, przegląd przez agenta, wylogowanie), wpisy
  dziennika, `doctor`; po `uninstall --purge` + `setup --restore` ponownie (po `panel reset-2fa`).

## Wpływ na launcher

- Brak zmian w launcherze: panel korzysta z tych samych danych co `blopctl` (paczki, katalog, hub).
- Wydanie paczki z panelu = to samo co `blopctl pack release` (podpis katalogu, ogłoszenie, `game.watch`).

## Otwarte pytania

- [ ] Sterowanie zdalnymi serwerami gry (rola `game` na innej maszynie) — w 0.9.0 tylko podgląd (ADR-0020 pkt 6).
- [ ] Na żywo przez SSE zamiast odpytywania — jeśli 3 s okaże się za wolne.

## Powiązane

- [ADR-0019](../01-project/decisions/ADR-0019.md), [ADR-0020](../01-project/decisions/ADR-0020.md)
- [blopctl](blopctl.md), [vps-server](vps-server.md), [game-server](game-server.md), [ci-release](ci-release.md),
  [deployment](deployment.md), [design-system](../05-design/design-system.md)
- Wiki GitHuba: `docs/github-wiki/Panel-www.md`
