# Kopie zapasowe, aktualizacje i konfiguracja

## Kopie zapasowe

Kreator włącza codzienną kopię (timer systemd) i trzyma 14 ostatnich w `/var/backups/blop/`. Kopia zawiera konta,
znajomych, paczki (źródła i opublikowane pliki), galerie, ustawienia i **klucz podpisu katalogu**, a na maszynie
z serwerami gry także światy.

```bash
sudo blopctl backup              # kopia teraz
sudo blopctl backup list
sudo blopctl restore /var/backups/blop/blop-<data>.tar.gz   # nazwy z backup list
```

Na czas kopii usługi kont i znajomych zatrzymują się na kilka sekund (launchery same ponowią połączenie).

**Kopia poza serwerem** — bez niej awaria dysku oznacza utratę kont i klucza (launchery przestaną ufać paczkom):

```bash
sudo blopctl config set backup.remote rsync:kopie@nas.lan:/kopie/blop
sudo blopctl config set backup.remote rclone:b2:blop-kopie     # dowolny zdalny dysk skonfigurowany w rclone
sudo blopctl config set backup.keep 30
```

## Przeprowadzka na inny serwer

1. Na starym: `sudo blopctl backup`, skopiuj plik kopii na nowy serwer.
2. Przestaw rekordy DNS na nowy adres.
3. Na nowym: `curl -fsSL …/install.sh | sudo sh -s -- --restore /ścieżka/kopia.tar.gz`
   (kreator weźmie domenę, admina i ustawienia z kopii).
4. Na starym: `sudo blopctl uninstall`.

Launchery nie zauważą zmiany — klucz katalogu i konta są te same.

## Aktualizacja

```bash
sudo blopctl update --check     # czy jest nowa wersja (status też to pokazuje)
sudo blopctl update             # lista zmian → kopia → nowa wersja → sprawdzenie
sudo blopctl update --rollback  # powrót do poprzedniej wersji
sudo blopctl update --to 0.4.1  # konkretna wersja
```

Nowy `blopctl` jest sprawdzany podpisem wydania. Gdy po aktualizacji coś nie działa, `blopctl` sam wraca do
poprzedniej wersji.

## Konfiguracja

```bash
sudo blopctl config show
sudo blopctl config get backup.keep
sudo blopctl config set network.mode proxy
sudo blopctl config set network.listen 127.0.0.1:8480
sudo blopctl config set updates.check false
sudo blopctl config set role services,game
sudo blopctl config apply        # po ręcznej edycji /etc/blop/blop.toml
```

Domeny i admina nie zmienia się przez `config` — to przeprowadzka (wyżej).

## Usługi

```bash
sudo blopctl start | stop | restart [caddy|drasl|hub]
sudo blopctl logs [caddy|drasl|hub] [-f] [-n 200]
sudo blopctl uninstall           # usługi znikają, dane i kopie zostają
sudo blopctl uninstall --purge   # także dane i kopie
```
