<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="brand/wordmark-dark.svg">
    <img alt="Blop" src="brand/wordmark-light.svg" height="72">
  </picture>
</p>

# Blop Launcher

Launcher do **Minecraft: Java Edition** dla paczki znajomych. Instalujesz go, zakładasz konto Blop z zaproszenia,
wybierasz serwer i klikasz **Graj**. Resztę launcher robi sam: pobiera Minecrafta, loader (Fabric, NeoForge, Forge),
Javę i mody, a po każdej zmianie paczki u admina aktualizuje je i pokazuje listę zmian.

Admin prowadzi wszystko na swoim serwerze programem **`blopctl`**:
- konta graczy i zaproszenia;
- paczki modów z Modrinth;
- ogłoszenia;
- galerie skinów i peleryn;
- serwery gry Minecraft, które aktualizują się same;
- kopie zapasowe.

**Dokumentacja dla graczy i adminów: [wiki projektu](https://github.com/Kassek-dev/blop-launcher/wiki).**

## Funkcje

- **Konta Blop** (serwer [Drasl](https://github.com/unmojang/drasl)): rejestracja z kodem zaproszenia; nie trzeba
  kupionego Minecrafta. Skin i peleryna ustawiane w launcherze.
- **Paczki z serwera**:
  - podpisany katalog;
  - synchronizacja modów z weryfikacją sum kontrolnych;
  - mody opcjonalne;
  - configi z zasadami nadpisywania;
  - lista zmian przy każdej aktualizacji.
- **Ustawienia paczki**: RAM, argumenty JVM, Java i rozdzielczość, naprawa plików, folder paczki.
- **Znajomi** (blop-hub):
  - kto jest online i w co gra;
  - „Dołącz” i zaproszenia do gry;
  - powiadomienia.
- **Serwer gry**:
  - status na banerze paczki;
  - automatyczne połączenie po starcie gry;
  - po stronie admina `blopctl game`: mody z paczki, aktualizacja przy wydaniu, kopie świata, konsola, whitelista.
- **Okno awarii**: rozpoznaje przyczynę (np. za mało pamięci) i wysyła log do admina pod krótkim kodem.
- **Samoaktualizacja** z GitHub Releases. Interfejs po polsku i angielsku.
- **Systemy**: Windows 10/11 i Linux (x86_64). Serwer: Linux x86_64 lub aarch64.

## Instalacja launchera

Wszystkie pliki są w [najnowszym wydaniu](https://github.com/Kassek-dev/blop-launcher/releases/latest).

**Windows**: pobierz i uruchom `Blop.Launcher_<wersja>_x64-setup.exe`. Instalator nie wymaga uprawnień administratora.
Jeśli SmartScreen pokaże ostrzeżenie, kliknij „Więcej informacji” → „Uruchom mimo to”.

**Linux** (każda dystrybucja): wpisz w terminalu, bez sudo:

```bash
curl -fsSL https://github.com/Kassek-dev/blop-launcher/releases/latest/download/install-launcher.sh | bash
```

Launcher pojawi się w menu aplikacji (Gry) i będzie się sam aktualizował. Ponowne uruchomienie polecenia
naprawia instalację. Do odinstalowania dopisz na końcu `-s -- --uninstall` (`… | bash -s -- --uninstall`):
dane gry zostaną; jeśli dodasz też `--purge`, skrypt usunie je po potwierdzeniu.

Alternatywy: plik `.AppImage` (aktualizuje się sam, ale nie dodaje skrótu w menu) albo `.deb` dla
Debiana i Ubuntu (bez automatycznych aktualizacji).

Dalej: [pierwsze kroki](https://github.com/Kassek-dev/blop-launcher/wiki/Pierwsze-kroki).

## Instalacja serwera

Potrzebujesz:
- maszyny z Linuksem (VPS, maszyna wirtualna, Raspberry Pi 4/5);
- domeny z rekordami DNS `auth.`, `packs.` i `hub.` wskazującymi na ten serwer;
- otwartych portów 80 i 443.

Instalacja:

```bash
curl -fsSL https://github.com/Kassek-dev/blop-launcher/releases/latest/download/install.sh | sudo sh
```

Skrypt instaluje `blopctl` (po sprawdzeniu podpisu) i uruchamia kreator. Kreator:
1. pyta o domenę, konto admina, porty i kopie zapasowe;
2. instaluje Dockera;
3. uruchamia usługi (Caddy z HTTPS, Drasl, blop-hub);
4. sprawdza, czy wszystko działa;
5. podaje link zaproszenia dla pierwszego gracza.

Pierwsza paczka i serwer gry:

```bash
sudo blopctl pack init survival --minecraft 1.21.1 --loader neoforge
sudo blopctl pack add survival modrinth:sodium
sudo blopctl pack release survival
sudo blopctl game add survival          # opcjonalnie: serwer Minecraft dla tej paczki
sudo blopctl pack release survival      # wydanie z adresem serwera gry dla launcherów
sudo blopctl invite create              # link zaproszenia dla gracza
sudo blopctl doctor                     # diagnoza
```

Opis wszystkich kroków i komend jest w wiki:
- [Instalacja serwera](https://github.com/Kassek-dev/blop-launcher/wiki/Instalacja-serwera);
- [Paczki modów](https://github.com/Kassek-dev/blop-launcher/wiki/Paczki-modow);
- [Serwer gry](https://github.com/Kassek-dev/blop-launcher/wiki/Serwer-gry);
- [Komendy blopctl](https://github.com/Kassek-dev/blop-launcher/wiki/Komendy-blopctl).

> Oficjalne wydania launchera łączą się z serwerem autora projektu. Żeby launcher łączył się z Twoim serwerem,
> zbuduj go z własnym adresem katalogu i kluczem
> ([Rozwój projektu → Wydania](https://github.com/Kassek-dev/blop-launcher/wiki/Rozwoj-projektu#wydania)).

## Rozwój

| Folder | Zawartość |
|--------|-----------|
| [app/](app/README.md) | launcher: Tauri 2 + Svelte 5 + Rust (`app/crates/blop-core` — logika) |
| [server/blopctl/](server/blopctl/) | program serwera (Rust) |
| [server/](server/README.md) | docker compose, blop-hub (TypeScript), lokalny serwer `server/dev.sh` |
| [schemas/](schemas/) | JSON Schema kontraktu serwer → launcher |
| [wiki/](wiki/README.md) | dokumentacja techniczna i decyzje (ADR) |
| [docs/github-wiki/](docs/github-wiki/) | źródło wiki na GitHubie |

Lokalnie, bez prawdziwej infrastruktury:

```bash
server/dev.sh up && server/dev.sh seed && server/dev.sh pack keygen   # serwer na *.localhost
cd app && npm ci && npm run tauri dev                                  # launcher
```

Szczegóły: [Rozwój projektu](https://github.com/Kassek-dev/blop-launcher/wiki/Rozwoj-projektu). O tym, jak pracujemy:
[CLAUDE.md](CLAUDE.md); postęp: [TODO.md](TODO.md); dziennik zmian: [CHANGES.md](CHANGES.md).

## Licencja

[LICENSE](LICENSE).
