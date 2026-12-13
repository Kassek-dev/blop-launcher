# Instalacja launchera

Wszystkie pliki są w [najnowszym wydaniu](https://github.com/Kassek-dev/blop-launcher/releases/latest).
Launcher sam się aktualizuje: nową wersję pobiera w tle i instaluje przy ponownym uruchomieniu
(wyjątek: pakiet `.deb` — wtedy pokazuje tylko informację z linkiem).

## Windows (10 i 11, 64-bit)

1. Pobierz `Blop.Launcher_<wersja>_x64-setup.exe`.
2. Uruchom. Instalacja jest dla Twojego użytkownika i nie wymaga uprawnień administratora.
3. Windows może pokazać ostrzeżenie SmartScreen („System Windows ochronił ten komputer”), bo instalator nie ma
   płatnego certyfikatu: kliknij **Więcej informacji → Uruchom mimo to**.

Odinstalowanie: *Ustawienia → Aplikacje → Blop Launcher → Odinstaluj*.

## Linux (każda dystrybucja, x86_64)

W terminalu, **bez sudo**:

```bash
curl -fsSL https://github.com/Kassek-dev/blop-launcher/releases/latest/download/install-launcher.sh | bash
```

Skrypt:
- pobiera najnowszy AppImage i sprawdza jego sumę kontrolną,
- zapisuje go w `~/.local/opt/blop-launcher/`,
- dodaje **Blop Launcher** do menu aplikacji (kategoria Gry) z ikoną i obsługą linków zaproszeń `blop://`,
- dodaje polecenie `blop-launcher` w `~/.local/bin`.

Ponowne uruchomienie tego samego polecenia naprawia albo aktualizuje instalację.

Odinstalowanie:

```bash
curl -fsSL https://github.com/Kassek-dev/blop-launcher/releases/latest/download/install-launcher.sh | bash -s -- --uninstall
```

Dane gry (światy, ustawienia, konto) zostają. Żeby usunąć także je, dodaj `--purge` — skrypt poprosi o wpisanie „usuń”.

**FUSE.** AppImage potrzebuje programu `fusermount` (pakiet `fuse3`, zwykle już zainstalowany; `libfuse2` nie jest
potrzebny). Bez niego skrypt ustawi uruchamianie z rozpakowaniem przy każdym starcie (działa, ale wolniej) i podpowie,
jak doinstalować `fuse3`.

### Ręcznie

- **AppImage**: pobierz `Blop.Launcher_<wersja>_amd64.AppImage`, nadaj prawo uruchamiania
  (`chmod +x`) i uruchom. Aktualizuje się sam, ale nie dodaje skrótu w menu.
- **Debian / Ubuntu / Mint**: `sudo apt install ./Blop.Launcher_<wersja>_amd64.deb`. Aktualizacje: pobierz nowy `.deb`
  (launcher pokaże, że jest nowa wersja).

## Gdzie launcher trzyma dane

| System | Folder |
|--------|--------|
| Windows | `%APPDATA%\blop-launcher` |
| Linux | `~/.local/share/blop-launcher` |

Tam są pobrane wersje Minecrafta, Java, paczki (`instances/<paczka>/.minecraft` — światy, zrzuty ekranu,
resourcepacki) i logi. Folder można przenieść w **Ustawienia → Gra** (np. na większy dysk); launcher przeniesie
wszystko sam. Hasło i tokeny konta są w systemowym magazynie haseł, nie w plikach.
