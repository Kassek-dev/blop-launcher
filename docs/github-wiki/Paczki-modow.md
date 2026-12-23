# Paczki modów (`blopctl pack`)

Paczka to jeden „serwer” widoczny w launcherze: wersja Minecrafta, loader, mody, configi, ustawienia pamięci i
opcjonalnie adres serwera gry. Źródło paczki to folder `/var/lib/blop/packs-src/<id>/` z plikiem `pack.toml`;
`blopctl pack release` zamienia go w podpisany manifest, który pobierają launchery.

Wszystkie komendy wykonuj przez `sudo`. Zmiany w `pack.toml` (komendami albo ręcznie) gracze zobaczą dopiero
po **`release`**.

## Pierwsza paczka

```bash
sudo blopctl pack init survival --minecraft 1.21.1 --loader neoforge   # fabric | neoforge | forge
sudo blopctl pack add survival modrinth:sodium        # mod z Modrinth + wymagane zależności
sudo blopctl pack add survival jei                    # sam slug = Modrinth
sudo blopctl pack release survival --note "Start serwera!"
```

`release` rozwiązuje wersje modów (najnowsze zgodne z wersją MC i loaderem), zapisuje je w `pack.lock.json`,
buduje manifest z listą zmian, podpisuje katalog i od razu sprawdza wynik. Gracze dostaną paczkę przy
następnym otwarciu launchera.

## Mody

| Polecenie | Co robi |
|-----------|---------|
| `pack add <id> modrinth:<slug>[@wersja]` | mod z Modrinth (konkretna wersja po `@`); wymagane zależności dochodzą same |
| `pack add <id> <slug> --optional [--off] [--description "…"]` | mod, który gracz może wyłączyć (`--off` = domyślnie wyłączony) |
| `pack add <id> <slug> --path shaderpacks/` | shadery, resourcepacki — inny folder (zwykle wykrywany sam z typu projektu) |
| `pack add <id> <slug> --server-only` | tylko serwer gry (np. Chunky) — gracze go nie pobierają |
| `pack add <id> <slug> --client-only` | tylko gracze (mody oznaczone tak na Modrinth — automatycznie) |
| `pack add <id> <slug> --both-sides` | gracze i serwer gry, nawet gdy Modrinth mówi inaczej (od 1.0.4) |
| `pack set <id> <mod> --side both\|client\|server\|auto` | zmienia, gdzie trafia mod z paczki; `auto` = według Modrinth (od 1.0.4) |
| `pack set <id> <mod> --optional [--off]` / `--required` | mod staje się opcjonalny albo obowiązkowy (od 1.0.4) |
| `pack add-file <id> <plik.jar>` | mod z Twojego dysku, gdy nie ma go na Modrinth (od 1.0.5); opcje jak przy `add` (`--optional`, `--server-only`…) |
| `pack replace-file <id> direct:<mod> <plik.jar>` | nowsza wersja moda dodanego z pliku; ustawienia zostają (od 1.0.5) |
| `pack remove <id> <mod>` | usuwa mod (`sodium`, `modrinth:sodium`, `direct:create`) |
| `pack update <id> [mody…]` | odświeża wersje (wszystkie albo wskazane) do najnowszych zgodnych |
| `--allow-beta` | przy `add`/`update`/`release`: przyjmij też betę nowszą niż wydanie. Od 1.0.3 mod bez stabilnego wydania dodaje się bez tej opcji: najnowsza beta, a gdy jej nie ma — alfa |


## Mody z pliku

Mod, którego nie ma na Modrinth, dodajesz jako plik (od 1.0.5; w panelu: **Wgraj plik…** albo przeciągnij plik na
listę w zakładce Zawartość). Plik trafia na serwer Blop, a launchery pobierają go stamtąd i sprawdzają sumy, tak jak
pliki z Modrinth.

```bash
sudo blopctl pack add-file survival ~/Pobrane/create-6.0.4.jar
#   ✓ dodano Create (direct:create)
sudo blopctl pack replace-file survival direct:create ~/Pobrane/create-6.0.5.jar
```

- Nazwa, wersja i id moda są odczytywane z pliku (Fabric, NeoForge, Forge). Klucz moda to `direct:<id>`.
- Mod Fabric oznaczony w pliku jako tylko kliencki trafia tylko do graczy, chyba że wybierzesz inaczej
  (`--both-sides`, `pack set … --side`).
- Plik dla innego loadera niż paczka zostanie dodany z ostrzeżeniem: sprawdź, czy to na pewno ten plik.
- `.zip` z `pack.mcmeta` trafia do `resourcepacks/`, z folderem `shaders/` do `shaderpacks/`.
- Pliku do 256 MB; nazwa bez `/`, tylko `.jar` albo `.zip`.
- **Sprawdź aktualizacje** obejmuje tylko mody z Modrinth: nowszą wersję moda z pliku wgrywasz sam przez
  `replace-file` (w panelu **Zmień… → Podmień plik…**). Lista zmian pokaże ją jako aktualizację.
- Upewnij się, że licencja moda pozwala go rozpowszechniać.

## Wydanie

```bash
sudo blopctl pack release <id>            # 1.0.0 → 1.0.1
sudo blopctl pack release <id> --minor    # 1.0.1 → 1.1.0   (--major → 2.0.0)
sudo blopctl pack release <id> --note "Nowy mod: Create"
sudo blopctl pack release <id> --no-announce
sudo blopctl pack release <id> --dry-run  # tylko podgląd: co się zmieni, nic nie jest publikowane
```

Lista zmian powstaje sama (dodane / zaktualizowane / usunięte mody, zmiana wersji MC lub loadera, RAM) plus
notatka z `--note` albo z pliku `NOTES.md` w folderze paczki. Domyślnie pojawia się też ogłoszenie „Nowa wersja”
przy paczce na 7 dni. Jeśli na tej maszynie działa serwer gry tej paczki, zaktualizuje się od razu
(z odliczaniem, gdy ktoś gra).

Opublikowanej wersji nie da się zmienić — poprawka to kolejne wydanie.

`--dry-run` pokazuje numer kolejnej wersji, zmiany w modach (jak w liście zmian) i pliki w `overrides/`
oraz `server-overrides/`, które doszły, zmieniły się albo zniknęły względem opublikowanej wersji. Nic nie zapisuje
(od 0.8.0).

## Wygląd w launcherze

```bash
sudo blopctl pack icon <id> --item sword-gold   # wbudowana animowana ikona: przedmiot-kolor (od 0.9.1)
sudo blopctl pack icon <id> ikona.png        # własny kwadratowy PNG 16–1024 px (ma pierwszeństwo)
sudo blopctl pack banner <id> baner.webp     # PNG/WebP ok. 2256×640
sudo blopctl pack icon <id> --remove         # ikona wybrana z id paczki
```

Przedmioty: `sword`, `pickaxe`, `potion`, `gem`, `apple`, `key`, `book`, `shield`, `axe`, `torch`, `bow`, `flower`,
`gear`, `crown`, `mushroom` (trzy ostatnie od 1.0.0);
kolory: `emerald`, `diamond`, `gold`, `redstone`, `lapis`, `amethyst`, `copper`, `quartz`. W panelu www wybierzesz
je z podglądem (Paczki → paczka → Ustawienia). Launchery starsze niż 0.9.1 pokażą ikonę wybraną z id.

Nazwę, opis (PL/EN), zalecany RAM i argumenty JVM ustawiasz w `pack.toml` (sekcje `[pack]`, `[memory]`, `[jvm]`).

## Usuwanie paczki

```bash
sudo blopctl pack delete <id>
```

Paczka od razu znika z katalogu, więc gracze przestają ją widzieć w launcherze; ich zainstalowane kopie i światy
zostają u nich na dysku. Pliki paczki przez **30 dni** leżą w archiwum (`/var/lib/blop/packs-src/.removed/`), potem
znikają na dobre. Archiwum nie trafia do kopii zapasowych. Jeśli paczka ma serwer gry na tej maszynie, najpierw
`sudo blopctl game remove <id>` (świat zostaje). W panelu www: paczka → Ustawienia → „Usuń paczkę…” (z hasłem).

```bash
sudo blopctl pack removed                    # usunięte paczki i do kiedy są trzymane
sudo blopctl pack restore <id>-<data>-<czas> # przywróć — wraca też do katalogu, bez nowego wydania
```

W panelu: Paczki → „Usunięte paczki” → **Przywróć** albo **Pobierz .zip** (pack.toml, configi, historia wydań).

## Configi i pliki gry (`overrides/`)

Pliki z `packs-src/<id>/overrides/` trafiają do folderu gry gracza (np. `overrides/config/sodium-options.json`).
Kiedy launcher je nadpisuje, określają reguły w `pack.toml`:

```toml
[overrides]
default_policy = "if-unmodified"   # nadpisz, jeśli gracz nie zmieniał pliku
rules = [
  { path = "options.txt", policy = "once" },        # tylko przy pierwszej instalacji
  { path = "config/blop/**", policy = "always" },  # zawsze
]
```

Pliki tylko dla serwera gry: `packs-src/<id>/server-overrides/`.

## Serwer gry w paczce

```bash
sudo blopctl pack set-server <id> mc.mojadomena.pl:25565
sudo blopctl pack release <id>
```

Launcher pokaże status serwera na banerze i połączy z nim po starcie gry. Zwykle nie trzeba tego robić ręcznie —
ustawia to [`blopctl game add`](Serwer-gry).

## Propozycje od graczy

Gracze mogą zaproponować swoją paczkę z launchera (od 0.7.0). Propozycje widzi tylko admin:

```bash
sudo blopctl pack proposals              # lista: numer, gracz, nazwa, MC, loader, liczba pozycji, komentarz
sudo blopctl pack proposal 3             # szczegóły: mody z wersjami, kto czego wymaga, pliki configu
sudo blopctl pack import 3 create-s2     # nowa paczka packs-src/create-s2 z propozycji nr 3
sudo blopctl pack proposals --remove 3   # usuń propozycję
```

`pack import` tworzy `pack.toml` z nazwą, wersją Minecrafta i loadera oraz serwerem gracza. Mody są dodane przez
`pack add`, **przypięte do wersji gracza** (`version = …`); usuń przypięcie, jeśli chcesz najnowsze. Configi gracza
lądują w `overrides/config/`. Pozycje, których nie da się już pobrać, są wypisane jako pominięte. Import niczego nie
publikuje: przejrzyj `pack.toml` (opis, RAM), potem `sudo blopctl pack release create-s2`.

## Paczka z modpacka (`.mrpack`)

Gotowy modpack z Modrinth (np. Fabulously Optimized) albo plik `.mrpack` może być punktem wyjścia paczki serwera
(od 0.8.0):

```bash
sudo blopctl pack import-mrpack fabulously-optimized fo        # najnowsze wydanie z Modrinth
sudo blopctl pack import-mrpack fabulously-optimized@14.1.2 fo # konkretna wersja
sudo blopctl pack import-mrpack ~/Pobrane/paczka.mrpack moja   # plik
```

Powstaje `packs-src/<id>` z wersją Minecrafta i loadera z modpacka. Każdy plik jest dodany jak przez `pack add`,
**przypięty do wersji z modpacka**, ze stroną z oznaczeń modpacka (tylko gracze / tylko serwer); mody opcjonalne
u graczy są opcjonalne w paczce. `overrides/` i `client-overrides/` trafiają do `overrides/`, `server-overrides/` do
`server-overrides/`.

Pliki z Modrinth są dodane jak przez `pack add`. Od 1.0.5 pliki modpacka z GitHuba i GitLaba oraz pliki `.jar`
z `overrides/mods/` są pobierane na serwer i dodane jak przez `pack add-file`. Pliki z innych adresów są wypisane jako
pominięte (w launcherze, przy imporcie do własnej paczki, nadal brane są tylko pliki z Modrinth). Modpack na Quilt nie zostanie zaimportowany. Import niczego nie publikuje: ustaw opis, RAM
i serwer w `pack.toml`, sprawdź `sudo blopctl pack release <id> --dry-run`, potem wydaj.

## Inne

```bash
sudo blopctl pack list      # paczki
sudo blopctl pack verify    # sprawdź opublikowane pliki: podpis, schematy, sumy
```

**Klucz podpisu katalogu** (`/var/lib/blop/secrets/catalog-signing.key`) tworzy `setup`. Launchery ufają tylko
temu kluczowi — nie zgub go (jest w kopiach zapasowych). `pack keygen --force` tworzy nowy klucz i **odcina
wszystkie wydane launchery** od paczek, dopóki nie dostaną nowej wersji z nowym kluczem.

Pełna pomoc: [Komendy blopctl → pack](Komendy-blopctl#blopctl-pack). Format plików:
[`schemas/examples/pack.toml`](https://github.com/Kassek-dev/blop-launcher/blob/main/schemas/examples/pack.toml).
