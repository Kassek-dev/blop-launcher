# Serwer gry (`blopctl game`)

`blopctl game` uruchamia serwer Minecraft dla wydanej paczki (kontener `itzg/minecraft-server`). Gracze logują
się na nim kontami Blop. Serwer ma te same mody co paczka (bez modów tylko dla graczy, z modami `--server-only`)
i **aktualizuje się sam** po każdym `pack release`.

Maszyna musi mieć rolę z serwerami gry (`setup` → „usługi + serwery gry” albo „tylko serwery gry”;
później: `sudo blopctl config set role services,game`).

## Nowy serwer

```bash
sudo blopctl game add survival
sudo blopctl game add survival --port 25566 --memory 8G --address mc.mojadomena.pl
```

`game add` pyta o akceptację [EULA Minecrafta](https://aka.ms/MinecraftEULA) (albo `--accept-eula`), wybiera wolny
port od 25565, proponuje RAM według zaleceń paczki i wolnej pamięci, instaluje mody i uruchamia serwer.
Gdy usługi Blop są na tej samej maszynie, od razu ustawia adres serwera w paczce — trafi on do launcherów
z najbliższym `sudo blopctl pack release <paczka>` (wtedy launcher pokaże status serwera i połączy z nim graczy).
Na osobnej maszynie wypisze komendę `pack set-server` do wykonania na maszynie z usługami.

Port gry musi być otwarty z internetu (TCP).

## Na co dzień

| Polecenie | Co robi |
|-----------|---------|
| `game list` | serwery na tej maszynie |
| `game status [paczka]` | wersja paczki, gracze online, TPS, RAM, rozmiar świata, ostatnia kopia |
| `game start / stop / restart <paczka>` | gdy ktoś gra — odliczanie 5 min na czacie; `--now` bez odliczania |
| `game logs <paczka> [-f]` | logi serwera |
| `game console <paczka>` | konsola serwera na żywo (komendy Minecrafta); wyjście Ctrl+D |
| `game say <paczka> <tekst>` | komunikat na czacie |
| `game op / deop <paczka> <nick>` | operatorzy (admin Blop jest nim zawsze) |
| `game whitelist <paczka> on/off`, `game allow / deny <paczka> <nick>` | whitelista |
| `game pregen <paczka> <promień>` | wygeneruj teren wokół spawnu (wymaga moda Chunky: `pack add <paczka> modrinth:chunky --server-only`) |

## Ustawienia

```bash
sudo blopctl game config survival                  # lista ustawień i wartości
sudo blopctl game config survival difficulty hard  # zmiana + restart (z odliczaniem)
sudo blopctl game config survival memory 8G
sudo blopctl game config survival motd "Serwer ekipy"
sudo blopctl game config survival seed ""           # pusta wartość = usuń ustawienie
```

Dostępne: `difficulty`, `mode`, `hardcore`, `pvp`, `seed`, `level-type` (te dwa przed utworzeniem świata),
`max-players`, `view-distance`, `simulation-distance`, `motd`, `spawn-protection`, `allow-flight`, `idle-timeout`,
`memory`.

## Aktualizacje paczki

Usługa `blop-game-watch` co 2 minuty sprawdza podpisany katalog. Przy nowej wersji paczki: pobiera mody, robi kopię
świata i restartuje serwer — od razu, gdy nikt nie gra, albo po 5 minutach z komunikatami na czacie
(i ogłoszeniem w launcherze). Po `pack release` na tej samej maszynie dzieje się to od razu.
Ręcznie: `sudo blopctl game update <paczka> [--now]`. Gdy aktualizacja się nie uda, serwer zostaje na poprzedniej
wersji, a `game status` pokazuje błąd; po naprawie paczki — `game update <paczka> --force`.

## Kopie świata

Codziennie razem z kopią usług (7 ostatnich w `/var/backups/blop/game/<paczka>/`) i przed każdą aktualizacją.

```bash
sudo blopctl game backup survival           # kopia teraz
sudo blopctl game backup survival --list
sudo blopctl game restore survival          # najnowsza kopia (albo podaj plik)
```

## Usunięcie

`sudo blopctl game remove <paczka>` — świat i kopie zostają; `--purge` usuwa też je.

## Serwer gry na osobnej maszynie

1. Na maszynie z usługami: `sudo blopctl status` (klucz publiczny katalogu) i `sudo blopctl game token`.
2. Na nowej maszynie: `curl -fsSL …/install.sh | sudo sh`, rola **tylko serwery gry**, podaj klucz i token
   (albo `--role game --catalog-key … --hub-token …`).
3. `sudo blopctl game add <paczka> --address mc.mojadomena.pl`, potem na maszynie z usługami wykonaj wypisaną
   komendę `pack set-server` i `pack release`.

Pełna pomoc: [Komendy blopctl → game](Komendy-blopctl#blopctl-game).
