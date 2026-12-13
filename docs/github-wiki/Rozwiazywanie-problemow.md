# Rozwiązywanie problemów

## Serwer

Zawsze zacznij od:

```bash
sudo blopctl doctor
```

Sprawdza usługi, DNS (także proxy Cloudflare), HTTPS, podpis katalogu, miejsce na dysku, wiek kopii, kopię poza
serwer, prawa plików, token admina i wersję — przy każdym problemie podaje, jak go naprawić.

| Objaw | Co sprawdzić |
|-------|--------------|
| Brak certyfikatu HTTPS | rekordy DNS `auth.`/`packs.`/`hub.` wskazują na serwer, porty 80/443 otwarte, Cloudflare bez proxy; `blopctl logs caddy` |
| Gracze nie widzą nowej wersji paczki | czy był `pack release`; `sudo blopctl pack verify` |
| „Nieprawidłowy podpis katalogu” w launcherze | klucz katalogu został zmieniony — przywróć `secrets/` z kopii |
| `blopctl` nie loguje się do Drasla | `sudo blopctl admin login` |
| Serwer gry nie startuje po aktualizacji | `blopctl game status <paczka>`, `blopctl game logs <paczka>`; po naprawie `game update <paczka> --force` |
| Gracz nie może wejść na serwer gry | port gry otwarty (TCP), whitelista (`game allow`), ban (`user unban`) |

## Launcher

| Objaw | Rozwiązanie |
|-------|-------------|
| Windows: „System Windows ochronił ten komputer” | **Więcej informacji → Uruchom mimo to** |
| Linux: AppImage się nie uruchamia | zainstaluj `fuse3` albo użyj [skryptu instalacyjnego](Instalacja-launchera) |
| Gra wyłącza się zaraz po starcie | okno awarii podpowie przyczynę; najczęściej za mało RAM-u (Ustawienia paczki) |
| Uszkodzone pliki, dziwne błędy modów | Ustawienia paczki → **Napraw pliki** |
| „Serwer kont niedostępny” | serwer Blop nie działa albo brak internetu — zgłoś adminowi |
| Nic nie pomaga | wyślij log z okna awarii i podaj adminowi **kod zgłoszenia** |

Logi launchera: `<folder danych>/logs/` (Windows `%APPDATA%\blop-launcher\logs`, Linux
`~/.local/share/blop-launcher/logs`).

Błędy i pomysły: [Issues](https://github.com/Kassek-dev/blop-launcher/issues).
