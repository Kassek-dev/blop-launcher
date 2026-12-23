# Gracze, zaproszenia i ogłoszenia

## Zaproszenia

Konto Blop założy tylko osoba z zaproszeniem.

```bash
sudo blopctl invite create            # jeden link
sudo blopctl invite create --count 5  # pięć naraz
sudo blopctl invite list              # niewykorzystane
sudo blopctl invite revoke <kod>
```

Każde zaproszenie to link `blop://invite/<kod>` (otwiera launcher) i zapasowa strona www rejestracji.
Wyślij graczowi link i odsyłacz do [instalacji launchera](Instalacja-launchera).

## Konta

```bash
sudo blopctl user list
sudo blopctl user ban <nick>          # nie zaloguje się (unban — odblokowanie)
sudo blopctl user password <nick>     # nowe hasło (gracz zapomniał albo ktoś przejął konto)
sudo blopctl user rename <nick> <nowy> # od 1.0.5: nowy nick (login zostaje), bez limitu 30 dni gracza
sudo blopctl user delete <nick>       # nieodwracalne
sudo blopctl admin login              # zaloguj blopctl na konto admina (gdy stracił dostęp)
sudo blopctl admin rotate-token       # od 1.0.3: unieważnij token admina i zapisz nowy
```

**Zmiana nicku** (od 1.0.5): gracz zmienia nick sam w launcherze (raz na 30 dni), admin w panelu (Gracze → ⋯ →
**Zmień nick…**) albo `blopctl user rename`. Zmianę wykonuje serwer (`blop-agent`), bo w Draslu gracz nie może zmienić
nicku sam. Login konta się nie zmienia, a gracz loguje się nowym nickiem albo starym loginem. Historia nicków jest
w panelu, a każda zmiana trafia do dziennika działań.

**Ktoś mógł poznać hasło admina?** Najpierw je zmień (w launcherze: Konto → **Zmień hasło…**), potem uruchom
`sudo blopctl admin rotate-token`. Sama zmiana hasła nie unieważnia tokenu, którego `blopctl` używa na serwerze.

Konta admina nie da się zablokować ani usunąć.

## Ogłoszenia w launcherze

```bash
sudo blopctl announce add "Restart serwera o 20:00" --important --days 1
sudo blopctl announce add "Nowa mapa w paczce!" --pack survival --en "New map in the pack!"
sudo blopctl announce add "Turniej w sobotę" --url https://mojadomena.pl/turniej --until 2026-12-31
sudo blopctl announce list
sudo blopctl announce remove <id>
```

Bez `--pack` ogłoszenie jest na ekranie Start, z `--pack` — przy paczce. `--important` wyróżnia je i wysyła
powiadomienie. Ogłoszenia pojawiają się od razu (katalog jest ponownie podpisywany) i znikają same po dacie
`--until`/`--days`. Gracz może zamknąć ogłoszenie u siebie. `pack release` dodaje automatyczne ogłoszenie
„Nowa wersja” (chyba że `--no-announce`).

## Galerie skinów i peleryn

Gracze wybierają z nich w launcherze (Konto).

```bash
sudo blopctl skin add zielony skin.png --name "Zielony"        # PNG 64×64 (albo 64×32), do 64 KB
sudo blopctl skin add alex-blop alex.png --slim                 # model z wąskimi rękami
sudo blopctl cape add blop peleryna.png --name "Peleryna Blop"  # PNG 64×32, do 64 KB
sudo blopctl skin list
sudo blopctl cape remove blop      # gracze, którzy jej używają, zachowują ją
```

## Zgłoszenia awarii

Gdy gra się wysypie, gracz może wysłać log z launchera i dostaje kod zgłoszenia.

```bash
sudo blopctl reports          # ostatnie 20
sudo blopctl report <KOD>     # szczegóły: system, paczka, wersje, log
```
