---
id: server-setup-guide
title: Instrukcja krok po kroku — serwer Blop od czystego Ubuntu Server
category: architecture
status: verified
updated: 2026-12-14
depends_on: [deployment, vps-server, ADR-0007]
related: [ci-release, pack-builder, blopctl, game-server, ADR-0009, drasl-auth-server]
sources: [server/prod.sh, server/.env.example, server/compose.proxy.yaml, server/caddy/Caddyfile, server/game/compose.yaml, server/blopctl/src/setup.rs, server/blopctl/src/config.rs, https://docs.docker.com/engine/install/ubuntu/, https://docs.docker.com/engine/network/packet-filtering-firewalls/, https://caddyserver.com/docs/automatic-https, https://caddyserver.com/docs/caddyfile/directives/reverse_proxy, https://letsencrypt.org/docs/rate-limits/, https://www.wireguard.com/quickstart/, https://docker-minecraft-server.readthedocs.io/, https://github.com/unmojang/drasl/blob/v4.0.2/doc/usage.md]
---

# Instrukcja krok po kroku — serwer Blop od czystego Ubuntu Server

> **TL;DR:** Pełna ścieżka od świeżo zainstalowanego Ubuntu Server (24.04 / 26.04 LTS) do działającego stacku Blop
> (`auth.`, `packs.`, `hub.` z certyfikatami Let's Encrypt), pierwszej paczki, kopii zapasowych i serwera gry.
> Każdy krok ma polecenia do skopiowania i ścieżki plików. Na końcu: [lista danych do przekazania](#co-przekazać-po-zakończeniu)
> potrzebnych do pierwszego wydania launchera. Skrót tej samej procedury i tło (dev a produkcja): [deployment](deployment.md).

> **Od wersji 0.2.0** serwer instaluje się jedną komendą i obsługuje programem `blopctl` ([blopctl](blopctl.md), ADR-0011):
> `curl -fsSL https://github.com/Kassek-dev/blop-launcher/releases/latest/download/install.sh | sudo sh`.
> **Ta strona jest w większości NIEAKTUALNA (dawny sposób, `git clone` + `prod.sh`).** `bloppo.pl` przeszedł na `blopctl`
> 2026-12-13 (`./prod.sh backup` → `sudo blopctl setup --restore <kopia> --role both`). Nadal aktualne są **kroki 1–4**
> (VM, system, SSH, zapora, DNS, sieć) — z uwagami „blopctl” przy krokach 3 i 4.5. Kroki **5–14** opisują `prod.sh`;
> ich odpowiedniki w `blopctl` są w tabeli niżej. Strona zostaje jako plan awaryjny (stary `~/blop-launcher` na VPS) i historia.

| Krok (dawne `prod.sh`) | Obecnie (`blopctl`) |
|---|---|
| 3 Docker ręcznie | opcjonalnie — `setup` sam instaluje Dockera skryptem `get.docker.com` (po potwierdzeniu) |
| 5–8 `.env`, `init`, `up`, `admin`, `keygen` | `curl -fsSL …/install.sh \| sudo sh` → kreator `blopctl setup`: domena, admin + hasło (konto przez API, bez przeglądarki), tryb sieci, kopie; klucz katalogu tworzony sam; podsumowanie wypisuje `BLOP_CATALOG_URL` i klucz publiczny |
| 7 zaproszenia w panelu www | `sudo blopctl invite create` |
| 9 `prod.sh pb …` | `sudo blopctl pack init\|add\|release …` ([pack-builder](pack-builder.md)) |
| 10 `prod.sh backup` + cron | `blop-backup.timer` (codziennie) + `backup.remote`; `sudo blopctl backup`, `restore` |
| 12 ręczny `~/blop-game` | `sudo blopctl game add <paczka>` ([game-server](game-server.md)) |
| 13 obsługa | `blopctl status\|doctor\|logs\|update\|reports` ([deployment](deployment.md) „Codzienna praca admina”) |

## Kontekst

Właściciel stawia serwer na VM w domu (Proxmox) dostępnej z internetu przez WireGuard ([ADR-0007](../01-project/decisions/ADR-0007.md)).
Ta strona to „ściąga” do wykonania przy klawiaturze; procedura została przećwiczona lokalnie (`./rehearsal.sh`, 2026-12-12) i jest
powtarzana w CI. Kroki zależne od sieci domowej (WireGuard, router, DNS) są opisane jako wzorce — **do weryfikacji** przy wdrożeniu.
Pierwsze wdrożenie (2026-12-12) trafiło na publiczny serwer, na którym systemowy Caddy obsługuje już inne strony — stąd wariant C (4.5).

## Szczegóły

### 0. Oznaczenia i przygotowanie

W całej instrukcji podmień:

| W tekście | Znaczy | Przykład |
|-----------|--------|----------|
| `twojadomena.pl` | Twoja domena | `blop.pl` |
| `blop` | użytkownik Linuksa na VM | — |
| `192.168.1.50` | adres VM w sieci domowej | — |
| `203.0.113.10` | publiczny adres punktu wejścia (VPS z WireGuardem lub router) | — |
| `blopadmin` | nazwa konta admina w Drasl (= `DRASL_ADMIN`) | — |

Potrzebujesz:
- dostępu do panelu DNS domeny,
- obrazu ISO **Ubuntu Server LTS** (amd64) w Proxmoxie,
- komputera z SSH (klucz SSH; jeśli go nie masz: `ssh-keygen -t ed25519` na swoim komputerze),
- dostępu do repozytorium GitHub (Settings → Secrets and variables) — albo przekazania danych Claude'owi (sekcja na końcu).

Zasoby VM (stack bez serwera gry): **2 vCPU, 4 GB RAM, 40 GB dysku** wystarczą z zapasem (Drasl i hub to małe bazy SQLite;
największe są pliki paczek w `public/`). Serwer gry potrzebuje osobno ok. 4–8 GB RAM (patrz krok 12).

### 1. VM w Proxmoxie i instalacja Ubuntu Server

1. Proxmox → *Create VM*: ISO Ubuntu Server, dysk 40 GB, 2 rdzenie, 4096 MB RAM, sieć `vmbr0`;
   w *System* zaznacz **Qemu Agent**.
2. Instalator Ubuntu:
   - język: English (komunikaty błędów łatwiej wyszukać), układ klawiatury: Polish;
   - typ: **Ubuntu Server** (nie „minimized”);
   - sieć: na razie DHCP (stały adres ustawimy w kroku 2) **albo** od razu *Edit IPv4 → Manual* z adresem `192.168.1.50/24`, bramą i DNS;
   - dysk: *Use an entire disk* + *LVM*. **Uwaga:** instalator domyślnie daje partycji `/` tylko część dysku —
     na ekranie podsumowania edytuj `ubuntu-lv` i ustaw rozmiar na maksimum (albo popraw po instalacji, krok 2.4);
   - profil: nazwa użytkownika `blop`, nazwa serwera np. `blop-srv`;
   - **zaznacz „Install OpenSSH server”**;
   - na liście *Featured server snaps* **nie zaznaczaj niczego** (zwłaszcza `docker` — instalujemy Dockera z oficjalnego repozytorium).
3. Po instalacji: odłącz ISO, restart.

### 2. Pierwsze logowanie i podstawy systemu

Na swoim komputerze:
```bash
ssh-copy-id blop@192.168.1.50     # kopiuje Twój klucz publiczny na VM
ssh blop@192.168.1.50
```

Na VM:
```bash
# 2.1 Aktualizacja i narzędzia
sudo apt update && sudo apt full-upgrade -y
sudo apt install -y git curl ca-certificates rsync qemu-guest-agent unattended-upgrades
sudo systemctl enable --now qemu-guest-agent

# 2.2 Strefa czasowa (daty kopii zapasowych i logów)
sudo timedatectl set-timezone Europe/Warsaw

# 2.3 Automatyczne poprawki bezpieczeństwa
sudo dpkg-reconfigure -plow unattended-upgrades      # odpowiedz "Yes"

# 2.4 (jeśli w instalatorze nie powiększyłeś / ) — rozciągnij partycję na cały dysk
sudo lvextend -r -l +100%FREE /dev/ubuntu-vg/ubuntu-lv
df -h /
```

**2.5 Stały adres IP** (jeśli w instalatorze było DHCP). Sprawdź nazwę karty (`ip -br a`, zwykle `ens18`) i nazwę pliku w
`/etc/netplan/` (`ls /etc/netplan/`, zwykle `50-cloud-init.yaml`). Edytuj `sudo nano /etc/netplan/50-cloud-init.yaml`:
```yaml
network:
  version: 2
  ethernets:
    ens18:
      dhcp4: false
      addresses: [192.168.1.50/24]
      routes:
        - to: default
          via: 192.168.1.1
      nameservers:
        addresses: [1.1.1.1, 9.9.9.9]
```
```bash
sudo chmod 600 /etc/netplan/50-cloud-init.yaml
sudo netplan try        # zatwierdź Enterem w 120 s; jeśli stracisz połączenie, wróci stara konfiguracja
```
Jeśli cloud-init nadpisuje plik przy restarcie: `echo 'network: {config: disabled}' | sudo tee /etc/cloud/cloud.cfg.d/99-disable-network-config.cfg`.
Alternatywa: rezerwacja DHCP na routerze dla adresu MAC VM.

**2.6 SSH tylko na klucze.** Najpierw upewnij się, że logowanie kluczem działa (krok 2 bez pytania o hasło). Utwórz
`sudo nano /etc/ssh/sshd_config.d/10-blop.conf`:
```
PasswordAuthentication no
KbdInteractiveAuthentication no
PermitRootLogin no
```
```bash
sudo sshd -t && sudo systemctl restart ssh
```
Nie zamykaj obecnej sesji — w **drugim** terminalu sprawdź `ssh blop@192.168.1.50`. Plik ma prefiks `10-`, więc wygrywa
z ewentualnym `50-cloud-init.conf` (sshd bierze pierwszą wartość).

**2.7 Zapora (UFW):**
```bash
sudo ufw allow OpenSSH
sudo ufw allow 80/tcp
sudo ufw allow 443/tcp
sudo ufw allow 443/udp
sudo ufw enable
sudo ufw status
```
Uwaga: porty publikowane przez Dockera omijają UFW (Docker kieruje ten ruch w tablicy `nat`, zanim zadziałają reguły UFW —
[dokumentacja Dockera](https://docs.docker.com/engine/network/packet-filtering-firewalls/)). W naszym stacku Docker publikuje tylko 80/443, więc to bez znaczenia,
ale nie dopisuj `ports:` do Drasla ani huba.

**Oracle Cloud (i podobne chmury):** obraz Ubuntu ma własne reguły `iptables` zamiast UFW (`/etc/iptables/rules.v4`, wpuszcza
tylko SSH). Zamiast UFW dopisz reguły przed końcowym `REJECT` i zapisz je:
```bash
sudo iptables -I INPUT 5 -p tcp -m multiport --dports 80,443 -m state --state NEW -j ACCEPT
sudo iptables -I INPUT 5 -p udp --dport 443 -j ACCEPT
sudo netfilter-persistent save
```
oraz w konsoli chmury: *Networking → Virtual Cloud Networks → (sieć) → Security Lists → Ingress Rules* — źródło `0.0.0.0/0`,
TCP 80, TCP 443, UDP 443.

### 3. Docker (oficjalne repozytorium)

```bash
sudo install -m 0755 -d /etc/apt/keyrings
sudo curl -fsSL https://download.docker.com/linux/ubuntu/gpg -o /etc/apt/keyrings/docker.asc
sudo chmod a+r /etc/apt/keyrings/docker.asc
echo "deb [arch=$(dpkg --print-architecture) signed-by=/etc/apt/keyrings/docker.asc] https://download.docker.com/linux/ubuntu \
$(. /etc/os-release && echo "${UBUNTU_CODENAME:-$VERSION_CODENAME}") stable" | sudo tee /etc/apt/sources.list.d/docker.list > /dev/null
sudo apt update
sudo apt install -y docker-ce docker-ce-cli containerd.io docker-buildx-plugin docker-compose-plugin
```

Ograniczenie rozmiaru logów kontenerów — utwórz `sudo nano /etc/docker/daemon.json`:
```json
{
  "log-driver": "json-file",
  "log-opts": { "max-size": "20m", "max-file": "5" }
}
```
```bash
sudo systemctl restart docker
sudo usermod -aG docker blop     # Docker bez sudo
exit                             # wyloguj się i zaloguj ponownie, żeby grupa zadziałała
```
Po ponownym zalogowaniu: `docker run --rm hello-world` i `docker compose version` (wymagane Compose v2).

**blopctl:** ten krok można pominąć — `blopctl setup` przy braku Dockera proponuje instalację oficjalnym skryptem
`get.docker.com`. Rotacja logów (`daemon.json`) nadal warta ustawienia. Grupa `docker` dla użytkownika jest zbędna
(`blopctl` działa przez `sudo`).

**Wszystkie dalsze polecenia uruchamiaj jako `blop`, bez `sudo`** — `prod.sh` nadaje plikom huba i paczek właściciela
według użytkownika, który go uruchamia (`HUB_USER`).

### 4. Sieć publiczna i domena

#### 4.1 Wymaganie

Z internetu do VM muszą dochodzić **TCP 80, TCP 443 i UDP 443** jako surowy ruch (bez przecinania TLS po drodze) — certyfikaty
wystawia Caddy na VM metodą HTTP-01. Serwer gry potrzebuje osobno TCP 25565 do swojej maszyny.

#### 4.2 Rekordy DNS (panel domeny)

| Typ | Nazwa | Wartość | Po co |
|-----|-------|---------|-------|
| A | `auth` | `203.0.113.10` | konta Blop (Drasl) |
| A | `packs` | `203.0.113.10` | katalog i pliki paczek |
| A | `hub` | `203.0.113.10` | znajomi, obecność, zgłoszenia awarii |
| A | `mc` | adres publiczny serwera gry | serwer gry (krok 12) |

- TTL 300 s na czas wdrożenia. IPv6 (`AAAA`) dodaj tylko, jeśli ruch IPv6 naprawdę dochodzi do VM — inaczej Let's Encrypt może się nie udać.
- Jeśli domena jest w Cloudflare: rekordy w trybie **DNS only** (szara chmurka), nie proxy.
- Sprawdzenie (z dowolnego komputera): `dig +short auth.twojadomena.pl` → `203.0.113.10` (to samo dla `packs` i `hub`).
- Zmienny publiczny adres domowy (wariant A) wymaga DDNS — wariant B ma stały adres VPS.

#### 4.3 Wariant A — przekierowanie portów na routerze domowym

Na routerze: przekieruj TCP 80, TCP 443, UDP 443 → `192.168.1.50`. Rekordy DNS wskazują na publiczny adres domu.

#### 4.4 Wariant B — publiczny VPS i tunel WireGuard (wzorzec, do weryfikacji)

Jeśli masz już działający routing WireGuard, wystarczy upewnić się, że spełnia 4.1, i pominąć ten punkt. Poniżej najprostszy
wzorzec: VPS z publicznym adresem `203.0.113.10` przekazuje porty do VM przez tunel `10.8.0.0/24`.

Na **VPS** (Ubuntu): `sudo apt install -y wireguard`, klucze: `wg genkey | tee vps.key | wg pubkey > vps.pub` (to samo na VM).
`/etc/wireguard/wg0.conf` na VPS (`eth0` = publiczna karta VPS):
```ini
[Interface]
Address = 10.8.0.1/24
ListenPort = 51820
PrivateKey = <zawartość vps.key>
PostUp   = sysctl -w net.ipv4.ip_forward=1
PostUp   = iptables -t nat -A PREROUTING -i eth0 -p tcp -m multiport --dports 80,443 -j DNAT --to-destination 10.8.0.2
PostUp   = iptables -t nat -A PREROUTING -i eth0 -p udp --dport 443 -j DNAT --to-destination 10.8.0.2
PostUp   = iptables -t nat -A POSTROUTING -o wg0 -j MASQUERADE
PostDown = iptables -t nat -D PREROUTING -i eth0 -p tcp -m multiport --dports 80,443 -j DNAT --to-destination 10.8.0.2
PostDown = iptables -t nat -D PREROUTING -i eth0 -p udp --dport 443 -j DNAT --to-destination 10.8.0.2
PostDown = iptables -t nat -D POSTROUTING -o wg0 -j MASQUERADE

[Peer]
PublicKey = <zawartość vm.pub>
AllowedIPs = 10.8.0.2/32
```
Na **VM** `/etc/wireguard/wg0.conf`:
```ini
[Interface]
Address = 10.8.0.2/24
PrivateKey = <zawartość vm.key>

[Peer]
PublicKey = <zawartość vps.pub>
Endpoint = 203.0.113.10:51820
AllowedIPs = 10.8.0.1/32
PersistentKeepalive = 25
```
Na obu: `sudo chmod 600 /etc/wireguard/wg0.conf && sudo systemctl enable --now wg-quick@wg0`; na VPS w zaporze otwórz
UDP 51820, TCP 80/443, UDP 443. Test: `ping 10.8.0.1` z VM, `sudo wg show` (świeży *latest handshake*).

Konsekwencja `MASQUERADE`: VM widzi wszystkie połączenia jako `10.8.0.1` (logi Caddy/Drasla nie pokażą prawdziwych adresów
graczy, a limity „na adres IP” w Draslu dotyczą wszystkich naraz). Dla grupy znajomych to akceptowalne; wariant bez maskarady
wymaga routingu zwrotnego przez tunel (policy routing) — patrz Otwarte pytania. Port gry (25565) przekazuje się analogicznie
do maszyny serwera gry.

#### 4.5 Wariant C — na serwerze działa już inne proxy (np. systemowy Caddy)

Gdy porty 80/443 na maszynie zajmuje już Twój reverse proxy z innymi stronami (np. Caddy zainstalowany z apt,
`sudo ss -ltnp 'sport = :80 or sport = :443'` pokazuje `caddy` spoza Dockera), Caddy Blop nie może ich przejąć. Wtedy:

1. W `~/blop-launcher/server/.env` dopisz (krok 5):
   ```bash
   BEHIND_PROXY=127.0.0.1:8480
   ```
   `./prod.sh` dołącza wtedy `compose.proxy.yaml`: Caddy Blop słucha tylko na `127.0.0.1:8480` zwykłym HTTP (bez certyfikatów),
   rozpoznaje `auth.`/`packs.`/`hub.` po nagłówku `Host` i ufa nagłówkom `X-Forwarded-*` z adresów prywatnych.
   Nagłówki cache dla paczek i limit rozmiaru zgłoszeń zostają po stronie Blop.
2. W `/etc/caddy/Caddyfile` (systemowy Caddy) dopisz blok — certyfikaty dla trzech subdomen wystawi on:
   ```
   auth.twojadomena.pl, packs.twojadomena.pl, hub.twojadomena.pl {
   	reverse_proxy 127.0.0.1:8480
   }
   ```
   ```bash
   sudo caddy validate --config /etc/caddy/Caddyfile && sudo systemctl reload caddy
   ```
   Caddy domyślnie przekazuje oryginalny `Host`, więc nic więcej nie trzeba. Inny proxy (nginx itp.) musi przekazywać
   `Host` i `X-Forwarded-Proto: https`.
3. Jeśli stack Blop stoi na innej maszynie niż proxy (np. w domu za WireGuardem), ustaw `BEHIND_PROXY=<adres-WireGuard-tej-maszyny>:8480`
   i w proxy `reverse_proxy <ten adres>:8480`; port 8480 wpuść w zaporze tylko z adresu proxy
   (Caddy Blop ufa `X-Forwarded-For` od adresów prywatnych — nikt poza proxy nie powinien móc się z nim połączyć).


**blopctl:** `setup` sam wykrywa zajęte porty 80/443 i proponuje tryb `proxy` (`--mode proxy --listen 127.0.0.1:8480`),
wypisując fragment konfiguracji do wklejenia w zewnętrzne proxy (pkt 2 bez zmian). **Punkt 3 (proxy na innej maszynie)
w `blopctl` nie jest obsługiwany** — `network.listen` musi być adresem loopback (`config.rs`); działa tylko z `prod.sh`.
Tak jest skonfigurowany `bloppo.pl` (systemowy Caddy + `127.0.0.1:8480`). Serwer gry na tej samej maszynie w trybie proxy
łączy się z `auth.` przez publiczny DNS i zewnętrzne proxy ([game-server](game-server.md)).

Sprawdzone lokalnie (2026-12-12): zewnętrzny Caddy z TLS → `127.0.0.1:8480` → rejestracja w Draslu, logowanie Yggdrasil,
hub i podpisany katalog (adresy `https://` w `authServer`/`hubServer`); dev-stack na 80/443 działał równolegle. Ten tryb sprawdza też CI.

### 5. Pobranie repozytorium i plik `.env` (dawne — `prod.sh`)

```bash
cd ~
git clone https://github.com/Kassek-dev/blop-launcher.git
cd ~/blop-launcher/server
cp .env.example .env
nano .env
```
Plik `/home/blop/blop-launcher/server/.env` (jedyny plik konfiguracyjny do edycji; jest w `.gitignore`, nie zawiera sekretów):
```bash
DOMAIN=twojadomena.pl
DRASL_ADMIN=blopadmin
# tylko w wariancie C (4.5): inne proxy na tej maszynie obsługuje 80/443
# BEHIND_PROXY=127.0.0.1:8480
```
Z niego `./prod.sh init` generuje konfigurację Drasla (`data/drasl/config.toml` z szablonu `drasl/config.toml.tmpl`) — nie edytuj
wygenerowanego pliku ręcznie, bo `init`/`up`/`update` go nadpisują; zmiany konfiguracji Drasla rób w szablonie (w repo).

### 6. Uruchomienie stacku (dawne — `prod.sh`)

**Najpierw** upewnij się, że DNS (4.2) już wskazuje na właściwy adres i porty (4.1) dochodzą do VM — Let's Encrypt
ogranicza nieudane próby do 5 na nazwę na konto na godzinę ([rate limits](https://letsencrypt.org/docs/rate-limits/)).
To samo dotyczy `blopctl setup`.

```bash
cd ~/blop-launcher/server
./prod.sh init      # sprawdza .env, tworzy data/ (drasl, hub, public, packs-src, secrets 0700)
./prod.sh up        # buduje hub, startuje Caddy + Drasl + hub (pierwszy raz kilka minut)
./prod.sh logs caddy   # szukaj "certificate obtained successfully" dla auth./packs./hub.; Ctrl+C kończy podgląd
./prod.sh status
```
Oczekiwany wynik `status`:
```
https://auth.twojadomena.pl/ → 200
https://packs.twojadomena.pl/catalog.json → 404     (200 po pierwszym wydaniu paczki, krok 9)
https://hub.twojadomena.pl/healthz → 200
```
Dodatkowo z zewnątrz (np. telefon na LTE): `https://auth.twojadomena.pl` otwiera stronę Drasla z kłódką.

### 7. Konto administratora i zaproszenia (dawne — `prod.sh`; `blopctl setup` zakłada konto sam)

```bash
./prod.sh admin
```
Wypisze jednorazowy link `https://auth.twojadomena.pl/web/registration?invite=…`. Otwórz go w przeglądarce i zarejestruj
konto o nazwie **dokładnie** `blopadmin` (= `DRASL_ADMIN`) i silnym haśle (menedżer haseł). To konto staje się adminem.

Zaproszenia dla graczy: zaloguj się na `https://auth.twojadomena.pl/web/admin` → *Invites* → *New invite* → wyślij link znajomemu.
Każdy link jest jednorazowy.

### 8. Klucz podpisu katalogu (raz!) (dawne — `prod.sh`; `blopctl setup` tworzy klucz sam)

```bash
./prod.sh keygen
```
Tworzy `data/secrets/catalog-signing.key` (prywatny — **nigdy nie kopiuj go poza kopie zapasowe**) i wypisuje klucz publiczny
oraz podpowiedź:
```
<klucz publiczny base64>
→ GitHub: Settings → Variables → BLOP_CATALOG_PUBKEYS; BLOP_CATALOG_URL=https://packs.twojadomena.pl/catalog.json
```
Ponowne `keygen` tylko wypisuje istniejący klucz. Wymiana klucza oznacza nowe wydanie launchera dla wszystkich — dlatego zaraz
po tym kroku zrób kopię zapasową (krok 10).

### 9. Pierwsza paczka (dawne — `prod.sh pb`; obecnie `sudo blopctl pack …`)

**Opcja A — przenieś paczkę przygotowaną lokalnie** (dev-stack). Na swoim komputerze, z folderu repo:
```bash
rsync -av server/data/packs-src/blop-neo blop@192.168.1.50:blop-launcher/server/data/packs-src/
```
**Opcja B — utwórz od zera** na VM:
```bash
./prod.sh pb init moja-paczka --minecraft 1.21.1 --loader neoforge
./prod.sh pb add moja-paczka modrinth:sodium
```
Plik źródłowy paczki: `/home/blop/blop-launcher/server/data/packs-src/<id>/pack.toml` — tu wpisz nazwę, opis, wymagania RAM
i (gdy serwer gry działa) adres serwera:
```toml
[server]
host = "mc.twojadomena.pl"
auto_connect = true
```
Publikacja i sprawdzenie:
```bash
./prod.sh pb release blop-neo
./prod.sh pb verify
./prod.sh status          # packs → 200
```
Katalog automatycznie zawiera `authServer` i `hubServer` z Twoją domeną. Kolejne wersje: edycja `pack.toml` / `pb add` /
`pb update` → `pb release`.

### 10. Kopie zapasowe (dawne — `prod.sh`; obecnie timer `blop-backup` i `backup.remote`)

```bash
./prod.sh backup
ls -l ~/blop-launcher/server/backups/
```
Archiwum `backups/blop-RRRRMMDD-GGMMSS.tar.gz` (prawa 600) zawiera bazy Drasla i huba, klucz katalogu, źródła i opublikowane
paczki oraz `.env`. Drasl i hub stoją wtedy kilka sekund.

**Codziennie z crona:** `crontab -e` i dopisz:
```
30 4 * * * cd ~/blop-launcher/server && ./prod.sh backup >> backups/backup.log 2>&1
```

**Kopia poza VM (obowiązkowa)** — wybierz co najmniej jedno:
- Proxmox: *Datacenter → Backup* — zadanie dla tej VM (vzdump / Proxmox Backup Server) na **inny dysk** niż dysk VM;
- pobieranie z innego komputera (np. Twojego), z crona tam:
  `rsync -a blop@192.168.1.50:blop-launcher/server/backups/ ~/blop-backups/`;
- chmura: `rclone` z szyfrowaniem (`crypt`) — w archiwum jest prywatny klucz katalogu.

**Test odtworzenia** (raz, zanim gracze zaczną grać): `./prod.sh restore backups/blop-….tar.gz` → `./prod.sh status` → logowanie
w przeglądarce. Poprzednie dane trafiają do `data.before-restore-…` (usuń ręcznie po sprawdzeniu, przez
`docker run --rm -v "$PWD:/s" alpine:3.22 rm -rf /s/data.before-restore-…` — część plików należy do roota).

### 11. Zmienne GitHub i pierwsze wydanie launchera

W repozytorium: *Settings → Secrets and variables → Actions → Variables*:

| Zmienna | Wartość |
|---------|---------|
| `BLOP_CATALOG_URL` | `https://packs.twojadomena.pl/catalog.json` |
| `BLOP_CATALOG_PUBKEYS` | klucz publiczny z kroku 8 |

(`TAURI_UPDATER_PUBKEY` i sekrety podpisu aktualizacji są już ustawione.) Możesz to zrobić sam albo przekazać wartości Claude'owi.
Potem wydanie 0.1.0: `python3 tools/bump_version.py 0.1.0`, commit, tag `v0.1.0`, push → szkic wydania w GitHub Releases →
publikacja ([ci-release](ci-release.md)).

### 12. Serwer gry (dawne — ręczny compose; obecnie `blopctl game add`, [game-server](game-server.md))

[ADR-0007](../01-project/decisions/ADR-0007.md) zakłada osobną maszynę; na start może to być też ta sama VM (wtedy dodaj jej
RAM). Na maszynie gry: Ubuntu + Docker jak w krokach 1–3, potem:
```bash
mkdir -p ~/blop-game && cd ~/blop-game
curl -fsSLO https://raw.githubusercontent.com/Kassek-dev/blop-launcher/main/server/game/compose.yaml
nano .env
```
`~/blop-game/.env`:
```bash
AUTH_URL=https://auth.twojadomena.pl/authlib-injector
MC_TYPE=NEOFORGE
MC_VERSION=1.21.1
```
W `~/blop-game/compose.yaml` zmień według potrzeb `MEMORY` (np. `6G`) i `MOTD`. Mody serwera (tylko te potrzebne po stronie
serwera, w tych samych wersjach co w paczce) wrzuć do `~/blop-game/data/mods/`. Start: `docker compose up -d`,
logi: `docker compose logs -f minecraft`. Uruchomienie oznacza akceptację [EULA Minecrafta](https://aka.ms/MinecraftEULA).

Sieć: TCP 25565 z internetu do tej maszyny (`sudo ufw allow 25565/tcp` + przekierowanie jak w 4.3/4.4), rekord `mc` w DNS.
Serwer gry musi sam łączyć się z `https://auth.twojadomena.pl` (sprawdzenie logowania graczy). Jeśli stoi w tej samej sieci
domowej, a router nie obsługuje „hairpin NAT”, dodaj w `compose.yaml` przy `minecraft`:
`extra_hosts: ["auth.twojadomena.pl:192.168.1.50"]`.

### 13. Codzienna obsługa (skrót) (dawne — `prod.sh`)

| Zadanie | Polecenie (w `~/blop-launcher/server`) |
|---------|------------------------------------------|
| Stan | `./prod.sh status` |
| Logi | `./prod.sh logs caddy` / `drasl` / `hub` |
| Aktualizacja serwera po zmianach w repo | `./prod.sh backup && ./prod.sh update` |
| Nowa wersja paczki | `./prod.sh pb update <id>` lub `pb add …` → `./prod.sh pb release <id>` |
| Ogłoszenie w launcherze | ~~`./prod.sh pb announce add …`~~ — od 0.5.0 nie działa (`pb` uruchamia `blopctl pack …`, a `announce` to osobna komenda); zamiast tego `scripts/pack.sh data <domena> announce add "Restart o 20:00" --important --days 1` albo `sudo blopctl announce …` |
| Zgłoszenia awarii od graczy | `./prod.sh reports`, `./prod.sh report BLOP-XXXX-XXXX` |
| Restart | `./prod.sh down && ./prod.sh up` |
| Aktualizacje systemu | automatycznie (unattended-upgrades); raz w miesiącu `sudo apt full-upgrade` + restart VM |

### 14. Rozwiązywanie problemów (`prod.sh`; dla `blopctl` najpierw `sudo blopctl doctor`)

| Objaw | Przyczyna / co zrobić |
|-------|------------------------|
| `up`: `failed to bind host port 0.0.0.0:80/tcp: address already in use` | port 80/443 zajmuje inny program: `sudo ss -ltnp 'sport = :80 or sport = :443'`; niepotrzebny → `sudo systemctl disable --now <usługa>`; obsługuje Twoje inne strony → wariant C (4.5) |
| Wariant C: `502` z zewnętrznego proxy | stack Blop nie działa albo zły port: `./prod.sh ps` (caddy: `127.0.0.1:8480->80/tcp`), `curl -H 'Host: auth.twojadomena.pl' http://127.0.0.1:8480/` |
| Oracle Cloud: porty 80/443 nie odpowiadają z zewnątrz | obraz Ubuntu ma własne reguły `iptables` (`/etc/iptables/rules.v4`, wpuszcza tylko SSH) i trzeba też otworzyć porty w *Security List* sieci VCN — patrz krok 2.7 |
| Z serwerów (GitHub Actions, serwer gry) `403`, z domu `200`; nagłówek `server: cloudflare` | rekordy w Cloudflare w trybie proxy (pomarańczowa chmurka) i ochrona przed botami blokuje centra danych — przełącz `auth`/`packs`/`hub` na **DNS only** (4.2). Wydanie sprawdza katalog z GitHub Actions, a serwer gry pyta `auth.` o logowanie graczy |
| `status` → `000` | DNS nie wskazuje na właściwy adres albo porty nie dochodzą; `dig +short auth.twojadomena.pl`, `./prod.sh logs caddy` |
| Caddy: `challenge failed`, `timeout during connect` | port 80 nie dochodzi do VM (router / WireGuard / zapora VPS); po poprawce Caddy sam ponawia |
| Caddy: `too many failed authorizations` | limit Let's Encrypt; odczekaj godzinę, najpierw napraw DNS/porty |
| `./prod.sh admin` nie znajduje linku | konto admina już istnieje — zaloguj się nim; zgubione hasło: `./prod.sh down`, usuń `data/drasl/state` (**kasuje konta**) |
| `permission denied` na `docker.sock` | nie wylogowałeś się po `usermod -aG docker` |
| `missing .env` / `set DOMAIN` | uruchamiasz z innego folderu niż `~/blop-launcher/server` albo `.env` ma `example.com` |
| Launcher: „podpis katalogu nieprawidłowy” | wydanie zbudowane z innym kluczem niż `data/secrets/catalog-signing.pub` — sprawdź `BLOP_CATALOG_PUBKEYS` |
| Serwer gry: „Invalid session” przy wejściu | zły `AUTH_URL` lub maszyna gry nie łączy się z `auth.` (hairpin, patrz krok 12) |

### Mapa plików

| Ścieżka na VM | Co | Ręcznie? |
|---------------|----|----------|
| `/etc/netplan/50-cloud-init.yaml` | stały adres IP | tak (krok 2.5) |
| `/etc/ssh/sshd_config.d/10-blop.conf` | SSH tylko na klucze | tak (2.6) |
| `/etc/docker/daemon.json` | rotacja logów | tak (3) |
| `/etc/wireguard/wg0.conf` | tunel (wariant B) | tak (4.4) |
| `/etc/caddy/Caddyfile` | systemowy Caddy przed stackiem (wariant C) | tak (4.5) |
| `~/blop-launcher/server/.env` | `DOMAIN`, `DRASL_ADMIN` | tak (5) |
| `~/blop-launcher/server/data/drasl/config.toml` | konfiguracja Drasla | nie — generowana z `drasl/config.toml.tmpl` |
| `~/blop-launcher/server/data/drasl/state/` | baza kont, skiny | nie |
| `~/blop-launcher/server/data/hub/` | baza huba, zgłoszenia awarii | nie |
| `~/blop-launcher/server/data/secrets/catalog-signing.key` | **prywatny** klucz katalogu | nie (krok 8) — nigdy nie udostępniaj |
| `~/blop-launcher/server/data/packs-src/<id>/pack.toml` | źródło paczki | tak (9) |
| `~/blop-launcher/server/data/public/` | opublikowany katalog i pliki | nie — pisze `pb release` |
| `~/blop-launcher/server/backups/` | kopie zapasowe | nie — `prod.sh backup` |
| crontab użytkownika `blop` | codzienna kopia | tak (10) |
| `~/blop-game/.env`, `~/blop-game/compose.yaml` | serwer gry | tak (12) |

### Co przekazać po zakończeniu

Do przygotowania pierwszego wydania i sprawdzenia całości potrzebuję **tylko danych publicznych**:

1. **Domena** (`twojadomena.pl`) i potwierdzenie, że `auth.`, `packs.`, `hub.` działają z zewnątrz — wklej wynik `./prod.sh status`
   (po kroku 9, z `packs` → 200).
2. **Klucz publiczny katalogu** — wynik `./prod.sh keygen` (linia z kluczem base64). Albo informacja, że sam ustawiłeś
   `BLOP_CATALOG_URL` i `BLOP_CATALOG_PUBKEYS` w GitHub.
3. **Identyfikatory opublikowanych paczek** — wynik `./prod.sh pb list` (lub `pb verify`).
4. **Adres serwera gry** (`mc.twojadomena.pl[:port]`) i jego wersja/loader, jeśli już działa — trafi do `[server]` w `pack.toml`.
5. **Gdzie trafiają kopie poza VM** (PBS / dysk / chmura) i potwierdzenie, że test odtworzenia (krok 10) przeszedł.
6. **Topologia sieci** w jednym zdaniu: przekierowanie na routerze, VPS + WireGuard (z maskaradą lub bez) czy wariant C (stack za istniejącym proxy, na której maszynie) — uzupełnię
   [ADR-0007](../01-project/decisions/ADR-0007.md) i zamknę pytanie S-2 w [vps-server](vps-server.md).
7. Wersja systemu i Dockera: `lsb_release -d; docker --version; docker compose version`.
8. Czy ktoś z Windowsem może przetestować instalator i aktualizację (NSIS) po wydaniu 0.1.0.

**Nie przesyłaj nikomu** (także Claude'owi): `data/secrets/catalog-signing.key`, plików z `backups/`, haseł (admin Drasla, VM),
linków zaproszeń, prywatnych kluczy WireGuard ani `~/.tauri/blop-updater.key`.

## Wpływ na launcher

- Launcher wydania dostaje tylko `BLOP_CATALOG_URL` i `BLOP_CATALOG_PUBKEYS` (krok 11); adresy `auth.` i `hub.` czyta z podpisanego
  katalogu, który pack-builder na VM wypełnia domeną z `.env`.
- Zmiana domeny w przyszłości: nowe rekordy DNS + `.env` + `./prod.sh up` + `pb release` + nowe wydanie launchera z nowym `BLOP_CATALOG_URL`
  (konta graczy w Draslu są powiązane z adresem `auth.` — zmiana domeny to też zmiana adresu serwera kont na serwerze gry).

## Otwarte pytania

- [ ] 🧑 Topologia publicznego punktu wejścia (router czy VPS + WireGuard) — kroki 4.3/4.4 do weryfikacji przy wdrożeniu.
- [ ] Wariant WireGuard bez maskarady (prawdziwe adresy graczy w logach i limitach Drasla) — tylko jeśli okaże się potrzebny.
- [x] Mody po stronie serwera gry: ręcznie czy automatycznie z paczki → **automatycznie**, `blopctl game` z manifestu (`serverFiles`, `side`; [game-server](game-server.md), ADR-0012).
- [ ] Czy przepisać tę instrukcję pod `blopctl` (kroki 1–4 + `install.sh`) i usunąć części o `prod.sh` po wycofaniu `prod.sh`? Dla graczy/adminów aktualna instrukcja jest w wiki GitHuba (`docs/github-wiki/`, strona „Instalacja serwera”).

## Powiązane

- [deployment](deployment.md) — skrót wdrożenia, konfiguracja dev a produkcja, kopie zapasowe.
- [vps-server](vps-server.md), [ADR-0007](../01-project/decisions/ADR-0007.md), [ADR-0009](../01-project/decisions/ADR-0009.md).
- [ci-release](ci-release.md) — zmienne GitHub i wydanie launchera; [pack-builder](pack-builder.md) — polecenia `pb` / `blopctl pack`.
- [blopctl](blopctl.md) — obecny instalator i program serwera; [game-server](game-server.md) — serwery gry.
- [Drasl](../02-minecraft/drasl-auth-server.md) — serwer kont.
