# Pierwsze kroki (gracz)

## 1. Konto Blop

Na serwerach Blop grasz **kontem Blop** — nie potrzebujesz kupionego Minecrafta ani konta Microsoft.

1. Poproś admina o **zaproszenie**. Dostaniesz link `blop://invite/…` albo kod.
2. Kliknij link (otworzy launcher) albo w launcherze wybierz **Mam zaproszenie** i wklej kod lub cały link.
3. Wybierz nazwę gracza (3–16 znaków: litery, cyfry, `_` — tak będzie Cię widać w grze) i hasło (min. 8 znaków).

Zaproszenie jest jednorazowe. Następnym razem logujesz się nazwą i hasłem; launcher pamięta logowanie.

**Zmiana hasła** (od 1.0.3): kliknij swój awatar → **Konto** → **Zmień hasło…**. Najpierw zamknij grę. Na innych komputerach
trzeba potem zalogować się nowym hasłem. Jeśli go nie pamiętasz, nowe ustawi admin.

**Zmiana nicku** (od 1.0.5): **Konto** → **Zmień nick…**, wpisz nowy nick i hasło. Nick można zmieniać raz na 30 dni.
Znajomi, światy, uprawnienia na serwerze i czas gry zostają, a znajomi przez 14 dni widzą „dawniej: …”. Potem logujesz
się nowym nickiem albo dotychczasowym loginem. Stary nick przez 30 dni zostaje zarezerwowany dla Ciebie.

## 2. Gra

- Na ekranie **Start** są serwery (paczki modów) udostępnione przez admina. Wybierz jeden i kliknij **Zainstaluj**: launcher
  pobierze Minecrafta, loader modów, właściwą Javę i mody (pasek pokazuje postęp). Potem przycisk zmieni się w **Graj**.
- Gdy admin wyda nową wersję paczki, zobaczysz **Zaktualizuj**: launcher pobierze tylko zmiany. Ich lista jest w
  zakładce **Zmiany**.
- Do wersji 1.0.0 był tylko przycisk **Graj**, który instalował, aktualizował i od razu uruchamiał grę.
- Jeśli paczka ma serwer gry, launcher łączy się z nim sam po starcie (można to wyłączyć w ustawieniach paczki).
  Na banerze paczki widać, czy serwer działa i ile osób gra.

### Ustawienia paczki
W **Przeglądzie** jest też **czas gry**: łącznie, ostatnie 7 dni i ostatnie sesje (od wersji 1.0.0, tylko na Twoim komputerze).

Zakładki paczki: **Przegląd**, **Mody**, **Zmiany**, **Ustawienia**. W ustawieniach:
- **RAM** — ile pamięci dostaje gra. Bez własnego ustawienia paczka bierze RAM z Ustawień launchera (Gra → Domyślny RAM),
  a przy „Według paczki” wartość zalecaną przez admina (od 1.0.5). Na suwaku widać obie wartości, a **Jak globalne**
  wraca do ustawienia z launchera,
- argumenty JVM i rozdzielczość,
- **mody opcjonalne** — włącz lub wyłącz dodatki, które admin oznaczył jako opcjonalne (np. shadery, minimapa),
- **Napraw pliki** — sprawdza wszystkie pliki paczki i pobiera uszkodzone,
- **Otwórz folder paczki** — światy, zrzuty ekranu, własne resourcepacki,
- **Usuń z tego komputera** (od 1.0.1) — zwalnia miejsce; światy jednoosobowe i zrzuty ekranu zostają, chyba że odznaczysz
  tę opcję. Paczkę możesz zainstalować ponownie.

Te same działania są w menu pod **prawym przyciskiem myszy** na paczce (od 1.0.1).

Pliki w folderze `mods/`, których nie ma w paczce, launcher usuwa — paczka zawsze jest taka, jak ustawił admin.

Chcesz własny zestaw modów? Zobacz [Własne paczki](Wlasne-paczki) (od 0.6.0).

## 3. Znajomi

W **Znajomi** dodajesz graczy po nicku. Widzisz, kto jest online i w co gra. Gdy znajomy gra na serwerze paczki,
możesz kliknąć **Dołącz**, a jego możesz **zaprosić** do gry u siebie. Gdy okno launchera jest schowane, przychodzą
powiadomienia systemowe (zaproszenia, ważne ogłoszenia, nowa wersja paczki).

## 4. Wygląd

W **Konto** zmienisz skin (klasyczny albo „slim”) z pliku albo z galerii serwera i wybierzesz pelerynę z galerii.
Od 1.0.5 postać jest w 3D: przeciągnij ją, żeby obrócić, wybierz animację (stoi, chodzi, biegnie, pauza), a pelerynę
obejrzysz też jako elytrę. Skin z pliku albo z galerii najpierw widzisz w podglądzie i zapisujesz go przyciskiem
**Zapisz ten skin**.

## 5. Gdy gra się wyłączy

Launcher pokaże okno **Gra się zamknęła** z rozpoznaną przyczyną (np. za mało RAM-u) i przyciskami **Zmień RAM
i zagraj**, **Napraw i zagraj**, **Pokaż log**. Możesz też wysłać log do admina — dostaniesz krótki **kod
zgłoszenia**, który przekazujesz adminowi (on zobaczy szczegóły komendą `blopctl report <kod>`).

## Ustawienia launchera
Język (polski / angielski), domyślny RAM, Java (domyślnie automatycznie), równoległe pobieranie i limit prędkości,
co robić po uruchomieniu gry i przy zamknięciu okna (np. schowaj do zasobnika), folder danych.
