# Instalacja serwera

Serwer Blop to trzy usługi w Dockerze, którymi zarządza program `blopctl`:
**Caddy** (HTTPS i pliki paczek), **Drasl** (konta graczy, logowanie w grze) i **blop-hub** (znajomi,
zgłoszenia awarii). Opcjonalnie na tej samej albo osobnej maszynie działają **serwery gry** Minecraft dla paczek.

## Wymagania

- Linux x86_64 albo aarch64 (VPS, maszyna wirtualna, Raspberry Pi 4/5), dostęp root (`sudo`).
  Docker instaluje kreator (Debian/Ubuntu — z oficjalnego repozytorium Dockera; na innych systemach zainstaluj
  Dockera z pluginem `compose` samodzielnie).
- **Domena** i trzy rekordy DNS (A/AAAA) na adres serwera:
  `auth.<domena>`, `packs.<domena>`, `hub.<domena>`. Przy Cloudflare wyłącz proxy (szara chmurka).
- Porty **80 i 443** otwarte z internetu (certyfikaty Let's Encrypt pobierają się same).
  Jeśli na maszynie działa już inne proxy (nginx, Caddy), kreator przełączy Blop w tryb „za proxy” i poda
  fragment konfiguracji do wklejenia.
- Serwer gry: port 25565 (kolejne paczki 25566, …) i RAM — zwykle 4–8 GB na paczkę z modami.

## Instalacja

```bash
curl -fsSL https://github.com/Kassek-dev/blop-launcher/releases/latest/download/install.sh | sudo sh
```

Skrypt pobiera `blopctl` dla Twojej architektury, sprawdza sumę kontrolną i podpis wydania, instaluje go do
`/usr/local/bin` i uruchamia kreator `blopctl setup`. Kreator pyta o:

1. **rolę maszyny** — usługi Blop, usługi + serwery gry, albo tylko serwery gry (usługi na innej maszynie),
2. **domenę** — i od razu sprawdza rekordy DNS,
3. **nick i hasło admina** — zakłada konto admina (to też zwykłe konto do gry),
4. **porty** — tryb bezpośredni (80/443) albo za innym proxy,
5. **kopie zapasowe** — codziennie, ile trzymać, opcjonalnie kopia poza serwer (rsync / rclone).

Na koniec tworzy klucz podpisu katalogu paczek, uruchamia usługi, sprawdza wszystko (`blopctl doctor`) i wypisuje
podsumowanie z linkiem zaproszenia dla pierwszego gracza.

Instalacja bez pytań (np. z automatu): wszystkie odpowiedzi jako flagi, np.

```bash
curl -fsSL https://github.com/Kassek-dev/blop-launcher/releases/latest/download/install.sh |
  sudo sh -s -- --domain mojadomena.pl --admin Admin --password-file /root/haslo --mode direct --yes
```

Pełna lista flag: [`blopctl setup`](Komendy-blopctl#blopctl-setup).

## Po instalacji

```bash
sudo blopctl status        # usługi, gracze w launcherze, propozycje, udostępnienia, miejsce huba, adresy, nowa wersja
sudo blopctl doctor        # pełna diagnoza z podpowiedziami naprawy
sudo blopctl invite create # link zaproszenia dla gracza
```

Dalej: [pierwsza paczka modów](Paczki-modow), [serwer gry](Serwer-gry).

## Serwer gry na osobnej maszynie

Na maszynie z usługami odczytaj klucz katalogu (`sudo blopctl status`) i token raportów (`sudo blopctl game token`),
a na drugiej maszynie zainstaluj tym samym poleceniem z rolą „tylko serwery gry” — kreator poprosi o oba.
Szczegóły: [Serwer gry](Serwer-gry).

## Pliki na serwerze

| Ścieżka | Zawartość |
|---------|-----------|
| `/etc/blop/blop.toml` | konfiguracja (`blopctl config`) |
| `/var/lib/blop/packs-src/` | źródła paczek: `pack.toml`, pliki, configi |
| `/var/lib/blop/public/` | to, co pobierają launchery (katalog, manifesty, galerie) |
| `/var/lib/blop/secrets/` | klucz podpisu katalogu — **tajny**, jest w kopiach zapasowych |
| `/var/lib/blop/{drasl,hub,caddy}/` | dane usług (konta, znajomi, certyfikaty) |
| `/var/backups/blop/` | kopie zapasowe |

Pliki `compose.yaml`, `Caddyfile` i konfigurację Drasla generuje `blopctl` — nie edytuj ich ręcznie.

## Własny serwer = własny launcher

Oficjalne wydania launchera mają wbudowany adres katalogu i klucz publiczny serwera właściciela projektu.
Żeby gracze korzystali z **Twojego** serwera, zbuduj launcher z własnymi ustawieniami (fork repozytorium,
zmienne GitHub `BLOP_CATALOG_URL` = `https://packs.<domena>/catalog.json` i `BLOP_CATALOG_PUBKEYS` = klucz publiczny
z `blopctl status`) — patrz [Rozwój projektu](Rozwoj-projektu#wydania).
