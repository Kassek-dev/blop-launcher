<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/Kassek-dev/blop-launcher/main/brand/wordmark-dark.svg">
    <img alt="Blop" src="https://raw.githubusercontent.com/Kassek-dev/blop-launcher/main/brand/wordmark-light.svg" height="64">
  </picture>
</p>

# Blop Launcher

Launcher do **Minecraft: Java Edition** dla paczki znajomych. Gracz instaluje launcher, zakłada konto Blop z
zaproszenia, wybiera serwer (paczkę modów) i klika **Zainstaluj**, a potem **Graj** — launcher sam pobiera Minecrafta, loader (Fabric,
NeoForge, Forge), Javę i mody, a przy każdym wydaniu paczki aktualizuje je z listą zmian.

Admin prowadzi wszystko na swoim serwerze programem **`blopctl`**: konta graczy, paczki modów, ogłoszenia,
galerie skinów i peleryn, serwery gry Minecraft, kopie zapasowe i aktualizacje.

## Dla graczy
- [Instalacja launchera](Instalacja-launchera) — Windows i Linux
- [Pierwsze kroki](Pierwsze-kroki) — konto, gra, znajomi, skin, co zrobić po awarii
- [Własne paczki](Wlasne-paczki) — własne zestawy modów z Modrinth, kopie paczek serwera, gra ze znajomymi (od 0.6.0)

## Dla admina serwera
- [Instalacja serwera](Instalacja-serwera) — jedno polecenie, kreator, DNS i porty
- [Paczki modów](Paczki-modow) — `blopctl pack`: tworzenie, mody, wydania
- [Serwer gry](Serwer-gry) — `blopctl game`: serwer Minecraft dla paczki
- [Gracze, zaproszenia i ogłoszenia](Gracze-i-ogloszenia) — `invite`, `user`, `announce`, `skin`, `cape`, `reports`
- [Kopie i aktualizacje](Kopie-i-aktualizacje) — `backup`, `restore`, `update`, `config`, przeprowadzka
- [Panel www](Panel-www) — zarządzanie serwerem z przeglądarki i telefonu (`admin.<domena>`, od 0.9.0)
- [Komendy blopctl](Komendy-blopctl) — pełna lista z pomocą każdej komendy
- [Rozwiązywanie problemów](Rozwiazywanie-problemow)

## Dla programistów
- [Rozwój projektu](Rozwoj-projektu) — budowanie, lokalny serwer w Dockerze, testy, wydania

Szczegółowa dokumentacja techniczna (decyzje, formaty, architektura) jest w repozytorium, w folderze
[`wiki/`](https://github.com/Kassek-dev/blop-launcher/tree/main/wiki). Ta wiki jest kopią `docs/github-wiki/` —
zmiany wprowadzaj w repozytorium.
