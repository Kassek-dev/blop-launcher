# Własne paczki (od 0.6.0)

Oprócz paczek od admina możesz składać własne: z modami, resourcepackami i shaderami z
[Modrinth](https://modrinth.com). Są tylko Twoje, na Twoim komputerze. Admin nic nie musi robić.

## Nowa paczka

W pasku bocznym, pod paczkami serwera, kliknij **+** (**Nowa paczka**) albo kartę **Nowa paczka** na ekranie Start
(sekcja **Twoje paczki**). Masz trzy drogi.

**Od zera:**
1. Podaj nazwę i wybierz ikonę: wylosuj albo wczytaj własny obrazek.
2. Wybierz loader:
   - **Fabric** — lekkie mody,
   - **NeoForge** — duże mody,
   - **Forge** — starsze wersje,
   - **Vanilla** — bez modów, ale z resourcepackami.
3. Wybierz wersję Minecrafta. Lista ma tylko pełne wydania, które obsługuje wybrany loader.

**Kopia paczki serwera.** Wybierz zainstalowaną paczkę od admina. Kopia zawsze zawiera mody i configi.
Dodatkowo, jeśli chcesz, może zawierać:
- ustawienia gry (`options.txt`, klawisze),
- resourcepacki i shadery,
- światy.

Kopia nie aktualizuje się razem z serwerem.

**Modpack (od 0.8.0).** Zakładka **Modpack**:
- wyszukaj modpack na Modrinth (od 1.0.5: filtry po lewej — wersja Minecrafta, loader, kategorie — sortowanie i
  **Pokaż więcej** aż do końca listy). Kliknięty modpack otwiera kartę z opisem, zrzutami, wersjami i informacją, ile
  plików zostanie pominiętych. Albo
- kliknij **Z pliku .mrpack…** i wskaż plik pobrany ze strony Modrinth lub wyeksportowany z innego launchera.

Przed importem widać wersję Minecrafta, loader, liczbę modów i listę plików, które launcher pominie. Launcher bierze
tylko pliki z Modrinth i configi modpacka. Pomija jary spoza Modrinth (np. z GitHuba) i jary schowane w configach. Bez
nich modpack może działać inaczej niż u autora. Po imporcie to zwykła własna paczka: nowe wersje modpacka nie
przychodzą same. Modpacki na NeoForge dla Minecrafta 1.20.1 nie są obsługiwane (NeoForge jest od 1.20.2), więc lista ich
nie pokazuje.

> Loadera i wersji Minecrafta nie da się później zmienić. Inna wersja to nowa paczka.

## Zawartość

Zakładka **Zawartość** pokazuje wszystko, co jest w paczce: mody, resourcepacki i shadery.
- Zakładka **+ Dodaj zawartość** to przeglądarka Modrinth, taka sama jak w panelu www. Pokazuje tylko to, co pasuje do
  Twojej paczki. Po lewej wybierasz rodzaj i kategorie, u góry szukasz i sortujesz.
- **Dodaj…** otwiera kartę moda: opis, galerię, wybór wersji i zależności. **Dodaj do paczki** instaluje go. Przycisk
  **Modrinth** otwiera stronę projektu. Kartę moda, który już masz, otworzysz kliknięciem jego nazwy.
- **Wersja** (od 1.0.2): na karcie wybierzesz konkretną wersję, zanim dodasz mod. Dla moda, który już jest w
  paczce, wybierz wersję i kliknij **Zmień wersję**. Wybrana wersja zostaje: launcher nie proponuje jej aktualizacji,
  dopóki nie ustawisz znowu **Najnowsza**.
- **Zależności dodają się same.** Przykład: Supplementaries dociągnie Moonlight Lib.
  - Launcher sprawdza też same pliki modów, więc dociągnie np. Fabric API, którego brakuje na liście zależności w Modrinth.
  - Jeśli czegoś nie znajdzie, pokaże komunikat **Brakuje: …**.
- **Shadery** potrzebują moda, który je ładuje: Iris (Fabric, NeoForge) albo Oculus (Forge). Launcher doda go sam.
- **Przełącznik** wyłącza mod bez usuwania go. Po kliknięciu **Usuń** launcher zapyta, czy usunąć też zależności,
  których nic już nie potrzebuje.
- Zmiany działają od razu. **Graj** tylko sprawdza pliki i pobiera brakujące.
- Paczka **vanilla** nie może mieć modów ani shaderów, tylko resourcepacki.

## Aktualizacje

Nic nie aktualizuje się samo. Przegląd i zakładka Zawartość pokazują **Dostępne aktualizacje (N)**. Możesz
zaktualizować wszystko naraz (**Aktualizuj wszystkie**) albo pojedynczy mod (kliknij nową wersję przy nim).

## Gra ze znajomymi

W **Przeglądzie**, w części **Gra wieloosobowa**, możesz wpisać adres serwera, np. `mc.example.com` albo
`mc.example.com:25566`.
- Launcher połączy się z nim po starcie. Możesz to wyłączyć.
- Znajomi widzą **Twoja nazwa · Paczka (własna) · adres**.
- Znajomy dostanie przycisk **Dołącz**, jeśli ma własną paczkę z tymi samymi modami, tą samą wersją Minecrafta i tym
  samym loaderem. Najprościej: udostępnij mu paczkę (niżej) i zagrajcie na tej samej wersji.
- **Zagraj ze mną** (od 0.7.0): gdy grasz w paczkę z adresem serwera, możesz zaprosić znajomego z menu w zasobniku
  (albo przyciskiem **Zaproś** w Znajomych, jeśli nie masz zasobnika). Znajomy dostanie pasek z **Dołącz** — działa,
  gdy ma paczkę z tymi samymi modami; gra łączy się wtedy z Twoim serwerem. Bez adresu serwera zaprosić się nie da.

## Udostępnianie znajomym (od 0.7.0)

**⋯ → Udostępnij znajomym…** wysyła paczkę kilku znajomym naraz.
- Znajomi dostają **mody, resourcepacki i shadery z Modrinth** (w Twoich wersjach) i **configi modów** (folder
  `config/`, do 5 MB).
- Nie dostają: wyłączonych modów, światów, Twoich ustawień gry (`options.txt`) ani plików spoza Modrinth (okno pokaże,
  które pominięto).
- Udostępnienie jest ważne **7 dni**. Znajomy offline zobaczy je po uruchomieniu launchera.

U znajomego paczka pojawia się w **Znajomi → Udostępnione Tobie** (i jako powiadomienie, gdy launcher jest schowany).
- **Podgląd i dodaj** pokazuje zawartość i pozwala zmienić nazwę. **Dodaj paczkę** pobiera mody z Modrinth.
- **Odrzuć** usuwa udostępnienie.
- Kopia jest niezależna: zmiany u Ciebie jej nie ruszają, a u niej — Twojej paczki. Na banerze widać **Od: nick · data**.

Gdy udostępnisz tę samą paczkę ponownie, znajomy z kopią zobaczy **nową wersję** (w Przeglądzie kopii albo przez
**Pokaż zmiany**): co dodane, usunięte i zaktualizowane.
- **Zostaw moje dodatki** — mody, które dodał sam, zostają.
- **Weź configi od …** — jego obecne configi trafiają do `config-backups/` w folderze paczki (3 ostatnie).
- Światy i ustawienia gry zostają zawsze.

## Propozycja dla admina (od 0.7.0)

**⋯ → Zaproponuj adminowi…** wysyła paczkę (to samo, co znajomym) z komentarzem. Admin może zrobić z niej paczkę
serwera — zobacz [Paczki modów](Paczki-modow#propozycje-od-graczy). Paczki vanilla nie da się zaproponować.

## Menu ⋯

Przycisk ⋯ obok **Graj** daje dostęp do tych opcji:
- **Duplikuj paczkę** — kopia z tymi samymi modami i ustawieniami. Światy kopiują się tylko, jeśli to zaznaczysz.
- **Zmień nazwę i ikonę**.
- **Otwórz folder**.
- **Napraw pliki**.
- **Usuń paczkę** — przed usunięciem launcher pokaże, ile światów i miejsca stracisz. Wspólne pliki (Minecraft, Java)
  zostają.

## Gdy coś nie działa

Okno **Gra się zamknęła** działa tak samo jak dla paczek serwera. Zgłoszenie wysłane adminowi jest oznaczone
jako „lokalna” i ma nazwę Twojej paczki. Często pomaga wyłączenie ostatnio dodanego moda przełącznikiem.
