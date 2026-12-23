# Panel www admina

Od wersji 0.9.0 serwerem można zarządzać z przeglądarki, także z telefonu: `https://admin.<twoja-domena>`.
Panel robi to samo co `blopctl` w codziennych sprawach: gracze i zaproszenia, paczki modów (dodawanie modów z
Modrinth, aktualizacje, configi, wydanie), skiny i peleryny, serwery gry (konsola, restart, kopie świata),
kopie zapasowe i dziennik działań.

W terminalu zostają: instalacja i odinstalowanie (`setup`, `uninstall`), aktualizacja `blopctl` (`update`),
przywracanie kopii (`restore`) i ustawienia (`config`).

## Włączenie

1. Dodaj rekord DNS **A** `admin.<domena>` → adres serwera (tak samo jak `auth.`, `packs.`, `hub.`).
2. Na serwerze:

   ```bash
   sudo blopctl panel enable
   sudo blopctl doctor        # sekcja „Panel www” i DNS/HTTPS admin.
   ```

3. **Tryb za proxy** (np. systemowy Caddy przed Blopem): dopisz `admin.<domena>` do bloku, który przekazuje
   `auth.`, `packs.` i `hub.` do Blopa, i przeładuj tamto proxy:

   ```
   auth.example.pl, packs.example.pl, hub.example.pl, admin.example.pl {
       reverse_proxy 127.0.0.1:8480
   }
   ```

   (adres po `reverse_proxy` to Twój `network.listen` — `blopctl config get network.listen`).

Przy nowej instalacji `setup` sam zapyta o panel (albo flaga `--panel`).

Wyłączenie: `sudo blopctl panel disable` (konta 2FA, sesje i dziennik zostają). Stan: `sudo blopctl panel status`.

## Logowanie

- Wchodzi tylko konto **admina** (to z `setup`), hasłem z gry.
- Przy pierwszym logowaniu panel pokaże kod QR: zeskanuj go aplikacją do kodów (np. Aegis, 2FAS, Google
  Authenticator) i wpisz 6 cyfr. Zapisz **8 kodów zapasowych** — każdy działa raz, gdy nie masz telefonu.
- Sesja trwa do 12 godzin, kończy się po godzinie bezczynności.
- Po 5 nieudanych próbach logowanie z tego adresu (albo na ten nick) jest blokowane na 15 minut.
- Ważne operacje (wydanie paczki, usunięcie konta, nowe hasło gracza) panel potwierdza Twoim hasłem.

**Zgubiony telefon:** na serwerze

```bash
sudo blopctl panel reset-2fa <nick-admina>
```

Wszystkie sesje się kończą, a przy następnym logowaniu ustawisz kod od nowa.

## Paczki

- **Paczki** pokazuje kafelki wszystkich paczek: ikona, loader i wersja Minecrafta, ostatnie wydanie, liczba
  niewydanych zmian. Kafelek „Nowa paczka” tworzy pustą paczkę (wersja Minecrafta z listy; widać tylko loadery, które
  ją mają — np. dla 1.20.1 nie ma NeoForge) albo paczkę z modpacka `.mrpack` / z Modrinth. Od 1.0.5 **Przeglądaj
  modpacki z Modrinth…** otwiera przeglądarkę jak „Dodaj mody” (wersja MC, loader, kategorie, sortowanie, „Pokaż
  więcej”), a kliknięty modpack — kartę z opisem, wersjami i tym, co import weźmie z Modrinth, co wgra na serwer
  (GitHub, GitLab, pliki z overrides) i co pominie.
- **Propozycje graczy** (od 1.0.5 w pełnym oknie): kto i kiedy wysłał, Minecraft, loader, serwer, rozmiar, liczby modów,
  resourcepacków i shaderów. Zakładki: **Zawartość** (ikony, wersje, typ, rozmiar, „wymagany przez”, link do Modrinth),
  **Różnice** z paczką serwera, z której gracz zrobił kopię (dodane, usunięte, inne wersje; wymaga launchera 1.0.5 u
  gracza) i **Configi** z podglądem plików. Panel sam sprawdza, czy wszystkie wersje są jeszcze na Modrinth; brakujące
  są pomijane przy tworzeniu paczki.
- Strona paczki ma zakładki: **Zawartość** (lista, aktualizacje, usuwanie, **Wgraj plik…**), **Dodaj mody** (przeglądarka Modrinth:
  mody, resourcepacki, shadery, datapacki; kategorie, sortowanie, od razu dla wersji i loadera paczki),
  **Configi**, **Wydania**, **Ustawienia** (adres serwera gry, ikona — wbudowana animowana albo własny PNG, baner, `pack.toml`).
- **Wersja moda** (od 1.0.2): przy dodawaniu wybierasz **Najnowszą** albo konkretną wersję z listy; w **Zawartości**
  zmienisz ją przyciskiem **Zmień…** (do 1.0.3: **Wersja…**). Wybrana wersja jest przypięta: **Sprawdź aktualizacje** ją pomija.
- **Beta i alfa** (od 1.0.3): gdy mod nie ma stabilnego wydania dla Twojej paczki, „Najnowsza” oznacza najnowszą betę, a potem
  alfę; panel ostrzega o tym przy wyborze. Tak samo działają zależności. Terminal nie jest do tego potrzebny.
- **Zmień…** przy modzie (od 1.0.4) ustawia też, **gdzie** mod trafia: gracze i serwer gry, tylko gracze, tylko serwer gry albo
  „Według Modrinth” (w nawiasie widać, co mówi Modrinth). Gdy Modrinth się myli, wybierz stronę ręcznie; to samo pole jest przy
  dodawaniu moda. Tam też zaznaczysz **Gracz może go wyłączyć** i **Domyślnie wyłączony**. Gracze dostaną zmianę po wydaniu.
- Mod domyślnie wyłączony nie trafia też na serwer gry.
- **Gracze** (od 1.0.5): ⋯ → **Zmień nick…** (login zostaje, bez limitu 30 dni), przy graczu „dawniej …” i historia nicków.
- **Galeria** (od 1.0.5): kliknięcie skina albo peleryny otwiera podgląd 3D (obrót, animacje, peleryna/elytra).
- **Mody z pliku** (od 1.0.5): **Wgraj plik…** w Zawartości albo przeciągnięcie plików `.jar`/`.zip` na listę. Nazwa
  i wersja są brane z pliku, a przy modzie widać „plik z serwera”. Gdy plik jest dla innego loadera niż paczka, panel
  ostrzega. Nowszą wersję wgrasz przez **Zmień… → Podmień plik…**: ustawienia moda zostają. Więcej:
  [Paczki modów](Paczki-modow#mody-z-pliku).
- Po aktualizacji serwera otwarta strona panelu pokaże przycisk **Odśwież stronę** (od 1.0.3).
- **Serwer gry** (od 1.0.2, w Ustawieniach): adres i „Łącz z serwerem od razu po starcie gry”. Paczki z przykładowym
  adresem (`mc.example.com`) nie da się wydać. Zmiana adresu dociera do graczy z następnym wydaniem.
- **Wydaj…** zawsze pokazuje podgląd zmian i prosi o hasło.
- **Usuń paczkę…** (Ustawienia) — wpisujesz id paczki i hasło; paczka znika graczom z launchera. Przez 30 dni jest
  w sekcji „Usunięte paczki” na liście paczek: **Przywróć** (wraca też do launchera) albo **Pobierz .zip**.

## Dziennik działań

Każda zmiana — z panelu i z terminalu (`sudo blopctl …`) — trafia do dziennika (zakładka „Dziennik”):
kto, skąd, co i z jakim wynikiem. Pliki leżą w `/var/lib/blop/audit/` (jeden na miesiąc), są w kopii zapasowej.

## Jak to działa (dla ciekawych)

- `blop-panel.service` — strona i API, **bez uprawnień roota** (użytkownik aplikacji).
- `blop-agent.service` — mały pomocnik z uprawnieniami roota; wykonuje tylko zamkniętą listę operacji
  (Docker, systemd, kopie, konta Drasla) i przyjmuje polecenia tylko od panelu.
- Caddy przekazuje `admin.<domena>` do panelu; panel nie nasłuchuje w sieci sam.

Szczegóły techniczne: ADR-0019 i ADR-0020 w repozytorium (`wiki/01-project/decisions/`).

## Problemy

| Objaw | Co zrobić |
|-------|-----------|
| `admin.<domena>` nie odpowiada | `sudo blopctl doctor` — DNS, certyfikat; w trybie proxy sprawdź blok w drugim proxy |
| 502 Bad Gateway | `sudo systemctl status blop-panel blop-agent`, `journalctl -u blop-panel -n 50` |
| „To konto nie ma uprawnień admina” | logujesz się kontem gracza — użyj konta admina z `setup` |
| Zablokowane logowanie | odczekaj 15 minut |
| Zgubiony telefon / kody | `sudo blopctl panel reset-2fa <nick>` |
