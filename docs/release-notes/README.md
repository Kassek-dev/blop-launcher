# Opisy wydań

Jeden plik na wersję: `<wersja>.md` (np. `1.0.0.md`). `release.yml` robi z niego treść wydania na GitHubie i opis
aktualizacji, który gracz widzi w launcherze („Co nowego”). Bez tego pliku wydanie się nie zbuduje.

- Nad pierwszą linią `---`: rzeczy dla graczy (to pokazuje launcher).
- Pod nią: panel, `blopctl`, instrukcje dla admina (tylko GitHub). Instrukcję instalacji dokleja `tools/release_notes.py`.
- Launcher rozumie: nagłówki `##`, listy `-`, `**pogrubienie**`, `` `kod` ``; z linków zostaje sam tekst.
- Opis trafia do launchera przy budowaniu — późniejsza zmiana wydania na GitHubie go nie zmieni.

Sprawdzenie: `python3 tools/release_notes.py 1.0.0`.
