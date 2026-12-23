---
id: pack-builder
title: Narzędzie admina paczek (blopctl pack, dawniej pack-builder)
category: architecture
status: verified
updated: 2026-12-23
depends_on: [modpack-manifest, ADR-0006]
related: [blopctl, vps-server, game-server, modrinth-api, modpack-formats, ADR-0005, ADR-0017, ADR-0021]
sources: [server/blopctl/src/pack/mod.rs, server/blopctl/src/pack/commands.rs, server/blopctl/src/pack/release.rs, server/blopctl/src/pack/lock.rs, server/blopctl/src/pack/source.rs, server/blopctl/src/pack/announce.rs, server/blopctl/src/pack/proposal.rs, server/blopctl/src/pack/modrinth.rs, server/scripts/pack.sh, docs/github-wiki/Komendy-blopctl.md, https://docs.modrinth.com/api/]
---

# Narzędzie admina paczek (blopctl pack, dawniej pack-builder)

> **TL;DR:** **Obecnie:** `blopctl pack …` / `blopctl announce …` — natywny kod Rust w `server/blopctl/src/pack/` (od 0.5.0).
> Admin edytuje `pack.toml`, a `release` rozwiązuje wersje (Modrinth), zapisuje `pack.lock.json`, generuje manifest z changelogiem,
> podbija `serial` i podpisuje katalog. Od 0.7.0 `pack proposals|import` zamienia propozycje graczy z huba w paczki.
> Lokalnie: `server/dev.sh pack …` (i `prod.sh pb …`) przez `server/scripts/pack.sh`.
> **Nieaktualne:** do 0.4.x było to osobne CLI w TypeScript (`tools/pack-builder/`, obraz `blop-pack-builder`, kontener
> w compose) — **usunięte 2026-12-13** po przeniesieniu 1:1 (decyzja właściciela). Id strony `pack-builder` zostaje dla linków.

## Kontekst

Decyzje: CLI w TS ([ADR-0005](../01-project/decisions/ADR-0005.md), historycznie), przepisane do `blopctl`
([ADR-0011](../01-project/decisions/ADR-0011.md) p. 12, 0.5.0), własny `pack.toml` (2026-12-11), podpis katalogu
([ADR-0006](../01-project/decisions/ADR-0006.md)), propozycje graczy ([ADR-0017](../01-project/decisions/ADR-0017.md), 0.7.0),
pliki modów z dysku admina ([ADR-0021](../01-project/decisions/ADR-0021.md)): jedyne źródła to Modrinth i serwer Blop.

## Szczegóły

### Pliki wejściowe (`packs-src/<id>/`)
- `pack.toml` — schemat `schemas/pack-source.schema.json`, przykład `schemas/examples/pack.toml`; `init` tworzy wzór
  (`[pack]` z `loader.version = "latest"`, `[memory]` 3072/4096 MB, `[overrides] default_policy = "if-unmodified"`,
  `options.txt` → `once`, zakomentowane `[server]` i `icon`).
- `pack.lock.json` — generowany (format niżej).
- `overrides/` — configi; `server-overrides/` — configi tylko serwera gry; `files/` — pliki modów wgrane przez admina (`direct`, ADR-0021); `NOTES.md` — opcjonalna
  notatka do następnego wydania; `icon.png`, `banner.(png|webp)` — z `pack icon|banner`; `releases/` — migawki wydań.

### Komendy (stan 0.7.0)

Pełna pomoc: `docs/github-wiki/Komendy-blopctl.md`.

| Komenda | Działanie |
|---------|-----------|
| `list` | paczki (foldery z `pack.toml`) |
| `init <id> [--minecraft 1.21.4] [--loader fabric\|neoforge\|forge]` | szkielet paczki: `pack.toml` + `overrides/`, `files/`, `server-overrides/` (bez ikony — launcher rysuje ją z id) |
| `add <id> <mod> [--optional [--off] [--description …]] [--path shaderpacks/] [--name …] [--allow-beta] [--server-only \| --client-only \| --both-sides]` | `modrinth:<slug>[@wersja]`, sam `<slug>` albo `direct:files/<plik>` (plik włożony ręcznie); dopisuje blok `[[mods]]` i rozwiązuje wymagane zależności |
| `add-file <id> <plik.jar\|.zip> [--optional [--off] [--description …]] [--path …] [--name …] [--server-only \| --client-only \| --both-sides]` | (ADR-0021) kopiuje plik do `files/` i dodaje wpis `source = "direct"` z `id` moda; nazwa, wersja, loader i strona z pliku (`jarmeta.rs`); ostrzeżenie, gdy plik jest dla innego loadera. Plik czyta root i podaje procesowi uid 1000 na stdin; panel: „Wgraj plik…” |
| `replace-file <id> <klucz> <plik>` | (ADR-0021) nowszy plik moda z serwera; `side`/`optional` zostają, stary plik z `files/` znika; panel: „Podmień plik…” |
| `set <id> <mod> [--side auto\|both\|client\|server] [--optional [--off] [--description …] \| --required]` | zmienia stronę i opcjonalność moda z paczki (panel: „Zmień…”, `PUT /packs/{id}/mod-settings`). Gdy mod „tylko serwer” trafia też do graczy, jego wymagane zależności z `side = "server"` tracą to nadpisanie. Zmianę widać jako niewydaną i w changelogu: porównanie z opublikowanym manifestem (`release::setting_changes`), bo pliki są te same. Od 1.0.4 |
| `remove <id> <mod>` | usuwa blok moda (klucz `sodium`, `modrinth:sodium`, `direct:create` albo `direct:files/x.jar`); plik z `files/`, którego nie używa już nic, też |
| `set-server <id> <host[:port]>` | adres serwera gry w launcherze (używa go `game add`) |
| `update <id> [mody…] [--allow-beta]` | odświeża wersje w lockfile (puste = wszystkie) |
| `release <id> [--major\|--minor\|--patch] [--note "…"] [--allow-beta] [--no-announce]` | build + publikacja (poniżej); domyślnie ogłoszenie „nowa wersja” przy paczce na 7 dni (F-34); na maszynie z serwerem gry od razu uruchamia `blop-game-watch` |
| `verify [--pubkey …]` | sprawdza `public/`: podpis, schematy, sumy manifestów, zasobów i plików |
| `keygen [--force]` | para Ed25519 → `secrets/catalog-signing.key` (+ `.pub`); tworzy ją `setup`; `--force` = rotacja (nowe wydanie launchera!) |
| `icon\|banner <id> <plik> \| <id> --remove` | (0.5.0, F-41) ikona: kwadratowy PNG 16–1024 px, ≤ 1 MB; baner: PNG szerszy niż wyższy albo WebP, ≤ 4 MB; ustawia `icon`/`banner` w `[pack]` |
| `proposals [--remove N]` | (0.7.0) propozycje paczek od graczy z huba: numer, gracz, data, nazwa, MC, loader, liczba pozycji, rozmiar configów |
| `import <nr> <id>` | (0.7.0) nowa paczka `packs-src/<id>` z propozycji (niżej) |
| `announce add "<tekst>" [--en …] [--pack <id>] [--important] [--url https://…] [--days N \| --until DATA]` / `announce list` / `announce remove <id>` | ogłoszenia (F-34): bez `--pack` na ekranie Start, z `--pack` przy paczce; każda zmiana ponownie podpisuje katalog (`serial + 1`); najwyżej 20 aktywnych |

**Nie zaimplementowane** (z pierwotnego projektu): `check`, `diff`, `rollback`, `export-server` (zastąpiony
polami `side`/`serverFiles` w manifeście — [game-server](game-server.md)). `release` sam waliduje schematy i po publikacji
uruchamia `verify`. W planie 0.8.0 (ADR-0018): `pack import-mrpack`, `pack proposal <nr>`, podgląd przed wydaniem.

### `release` krok po kroku
1. Rozwiązanie wersji (wpisy nowe lub ze zmienionym `version`/MC/loaderem; reszta z lockfile) → nowy `pack.lock.json`.
2. Changelog: różnica z migawką poprzedniego wydania (`releases/<wersja>.lock.json`): added/updated/removed, zmiana MC/loadera
   i minimalnego RAM-u + notatka (`--note` albo `NOTES.md`, przenoszony do `releases/<wersja>.notes.md`); w manifeście
   ostatnie 10 wpisów historii.
3. Hashowanie overrides i plików `direct` (sha1 + sha512); pliki wersji powstają w `public/packs/<id>/<wersja>.tmp/` i są
   przenoszone jednym `rename` — opublikowana wersja jest niezmienna (ponowny release tej samej wersji = błąd). Pliki `direct`
   leżą wspólnie w `packs/<id>/files/<sha1[0..16]>/<nazwa>` (od ADR-0021): nowa treść pod tą samą nazwą dostaje nowy adres,
   więc cache `immutable` w Caddy i starsze wersje paczki są bezpieczne.
4. Manifest → walidacja schematem → `public/packs/<id>/<wersja>/manifest.json`.
5. Ogłoszenia: auto-ogłoszenie nowej wersji (zastępuje poprzednie tej paczki, 7 dni; `--no-announce` wyłącza), wygasłe usuwane.
6. Nowy `catalog.json` (`serial + 1`, `announcements`, sha256 manifestu, `installSize`, `authServer`/`hubServer` z domeny) →
   podpis → zapis atomowy (plik tymczasowy + `rename`): **najpierw `catalog.json.sig`, potem `catalog.json`** (launcher toleruje
   chwilową niezgodność ponowieniem).
7. Podbicie `version` w `pack.toml` (domyślnie `--patch`; `0.0.0` po `init` → `1.0.0`), migawka lockfile, `verify`.

### Rozwiązywanie źródeł
- **Modrinth** (`modrinth.rs`): wersje projektu filtrowane po loaderze i wersji MC; wybór: przypięta wersja (id albo
  `version_number`) albo najnowsza `version_type = "release"` (od 1.0.3 bez wydania: najnowsza `beta`, potem `alpha`; `--allow-beta` = beta nowsza niż wydanie wygrywa); plik `primary` (inaczej pierwszy);
  hashe z API. Endpoint `GET /v2/project/{id|slug}/version` — [Modrinth API](../03-modding/modrinth-api.md).
- **Zależności**: wymagane (`required`) dodawane automatycznie; opcjonalne — nie.
- **Pliki z serwera** (`direct`, ADR-0021): sha1/sha512 z pliku; `versionNumber` = wersja z metadanych moda (inaczej
  8 znaków sha1); nazwa z `name` w `pack.toml`, potem z pliku; strona: `side` z `pack.toml`, inaczej Fabric
  `environment`, inaczej obie. `url` = `<packs>/packs/<id>/files/<sha1[0..16]>/<nazwa>`.
- **Strona (ADR-0012)**: lockfile zapisuje stronę z Modrinth (`client_side`/`server_side = unsupported` → `server`/`client`;
  paczki zasobów i shadery → `client`); `side` w `pack.toml` (`client` | `server` | `both`) albo `--server-only`/`--client-only`
  ją nadpisuje. Stare lockfile bez strony: `release` dociąga ją z Modrinth. Mody `server` → `serverFiles[]`, `client` → `files[]`
  z `side: "client"`; folder `server-overrides/` → `serverOverrides[]`. Zależności moda tylko-serwerowego dostają `side = "server"`.
- **Loader `latest`** (`minecraft.rs`): Fabric — najnowszy stabilny z meta; NeoForge — najnowszy bez `-beta` dla prefiksu MC;
  Forge — promos (recommended → latest). `java.major` z version JSON Mojanga (nadpisanie: `[jvm] java_major`).

### `pack.lock.json`
`{lockVersion, minecraft, loader: {type, version}, javaMajor, mods: [{key, spec, name, versionNumber, path, source, url, hashes,
size, side?}]}`; `key` = `modrinth:<slug>` / `direct:<id moda>` (starsze wpisy bez `id`: `direct:files/<plik>`). (Wcześniejszy plan z `projectId`, `versionId/fileId`
i zależnościami w lockfile nie został wdrożony.) Wpis jest ponownie rozwiązywany, gdy zmieni się `version`, MC lub loader
albo przy `update`. Polityka overrides: ostatnia pasująca reguła wygrywa.

### Propozycje graczy → paczka (0.7.0, F-31, ADR-0017)
- Propozycje trzyma hub (`/v1/proposals` z launchera). `blopctl` czyta je CLI huba w kontenerze:
  `node src/cli.ts proposals` (lista), `proposal <nr>` (pełny opis + zip `config/` w base64), `proposal-remove <nr>`.
- `pack import <nr> <id>`: proces root czyta propozycję i przekazuje ją **na stdin** procesowi potomnemu działającemu jako uid 1000.
  Ten: sprawdza opis (`blop_core::share::check`), odrzuca paczki vanilla (bez loadera) i zajęte id, robi `init` z MC i loaderem
  gracza (wersja loadera przypięta, nie `latest`), nazwę z propozycji, komentarz `# Proposal #N from <gracz>: …` na górze
  `pack.toml`, `set-server` z adresu gracza, configi rozpakowane bezpiecznie do `overrides/config/`, potem `add` każdej pozycji
  jako `modrinth:<projectId>@<wersja gracza>` (najpierw zależności; resourcepacki/shadery do swoich folderów). Pozycje, których
  nie da się dodać, są wypisane z powodem; błąd ogólny usuwa cały `packs-src/<id>` (nic na pół). Paczka nie jest wydawana —
  admin sprawdza i robi `release`; propozycję usuwa `pack proposals --remove <nr>`.

### Uruchamianie
- Serwer z `blopctl`: `sudo blopctl pack release survival-2027` — `blopctl` uruchamia sam siebie jako uid 1000
  (zmienna `BLOPCTL_PACK_ENV` z JSON-em: foldery `/var/lib/blop/{packs-src,public,secrets}` i adresy `https://{packs,auth,hub}.<domena>`)
  — prawa, jakie miał kontener; symlink w `packs-src` nie daje zapisu jako root. Bez roota (poza piaskownicą `BLOP_ROOT`)
  — błąd „uruchom przez sudo”. `icon`/`banner`/`proposals` działają w procesie roota (obrazy zapisywane jako uid 1000, `packimg`).
- Dev-stack i stare wdrożenie: `server/scripts/pack.sh <data> <domena> pack|announce …` (jako zwykły użytkownik, nie root)
  buduje `blopctl` (cargo, albo `BLOPCTL_BIN`) i ustawia tę samą zmienną dla folderu danych; `./dev.sh pack …`,
  `./dev.sh announce …`, `./prod.sh pb …`, `./prod.sh keygen`.

### Moduły (`server/blopctl/src/pack/`)
`source` (pack.toml + edycje tekstowe z zachowaniem komentarzy), `lock`, `modrinth`, `minecraft` (Java, wersje loaderów),
`release`, `announce`, `sign` (Ed25519, klucz PKCS#8 PEM — ten sam format, co pisał Node), `verify`, `schema` (crate
`jsonschema`, schematy z `schemas/` wbudowane w binarkę), `proposal`, `commands`, `util`.

### Historia: przeniesienie z TS (2026-12-13)
Sprawdzone na prawdziwym Modrinth: wydania na przemian Rust → TS → Rust na tym samym stanie, każde zweryfikowane drugą
implementacją (podpis, sumy, schematy); te same pola manifestu i katalogu. Przykłady w `schemas/examples/` (katalog z podpisem)
powstały w TS i są testem zgodności w `blopctl`. Po przeniesieniu `tools/pack-builder/`, usługa `pack-builder` w compose
i obraz `blop-pack-builder` zniknęły (obraz budowany jeszcze dla 0.2.0–0.4.x).

## Wpływ na launcher

- Launcher nie rozwiązuje wersji — dostaje gotowe `url` + `hashes` ([architecture-overview](architecture-overview.md)).
- Changelog i opisy przychodzą gotowe do wyświetlenia (PL/EN).
- Propozycja z launchera (F-31) musi zawierać `projectId` i wersję każdej pozycji z Modrinth — `import` przypina dokładnie te
  wersje; pozycje spoza Modrinth nie przejdą.

## Otwarte pytania

- [x] `export-server` → zastąpiony polami `side`/`serverFiles` w manifeście i `blopctl game` (ADR-0012, 2026-12-12).
- [ ] Panel www dla admina (przed 1.0.0, F-48 — zakres do ustalenia).
- [x] Wersja TS po przeniesieniu do `blopctl` → **usunięta**, dev-stack na `blopctl pack` (właściciel, 2026-12-13).
- [x] Mody spoza Modrinth → pliki wgrywane na serwer (`add-file`, panel), bez kolejnych zewnętrznych API (ADR-0021, 2026-12-23).
- [ ] `check`/`diff`/`rollback` — czy „podgląd przed wydaniem” z 0.8.0 (ADR-0018) zastępuje `diff`?

## Powiązane

- [Manifest paczki](../03-modding/modpack-manifest.md), [ADR-0006](../01-project/decisions/ADR-0006.md) — format wyjścia.
- [blopctl](blopctl.md) — program serwera; [Serwer VPS](vps-server.md) — gdzie działa; [game-server](game-server.md) — `side`, `serverFiles`.
- [Modrinth API](../03-modding/modrinth-api.md), [Formaty paczek](../03-modding/modpack-formats.md).
- [ADR-0005](../01-project/decisions/ADR-0005.md) — pierwotna decyzja (TS); [ADR-0017](../01-project/decisions/ADR-0017.md) — propozycje paczek.
