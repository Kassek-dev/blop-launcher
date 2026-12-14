# Makiety (kopie artefaktów)

Lokalne kopie projektów graficznych publikowanych jako artefakty (zasada „wszystko lokalnie” z `CLAUDE.md`).
Pliki `.dc.html` to format kanwy Design (wymagają środowiska artefaktu do pełnego renderu); źródło prawdy o stylu:
[`../design-tokens.json`](../design-tokens.json), [`../design-system.md`](../design-system.md).

| Wersja | Data | Zawartość | Artefakt |
|--------|------|-----------|----------|
| `v1-home/` | 2026-12-11 | Ekran główny V-03 (interaktywny: wybór paczki, GRAJ → postęp aktualizacji) + 3 propozycje logo (A Kropla, B Kostka, C Napis) | https://claude.ai/artifact/797bBfb71u1nx9zeuwtdwV |
| `v2-views/` | 2026-12-11 | Pełna kanwa (strony v1 i v2): typografia v0.2; V-01 powitanie + rejestracja z zaproszeniem; V-02 logowanie; V-10 Start z paskiem V-08; V-03/V-04 Serwer: Przegląd / Zmiany; V-06 Ustawienia serwera (suwak RAM); V-05 instalacja; V-07 ustawienia launchera; V-09 crash i V-11 konto (po MVP). Komponenty: `TitleBar`, `Sidebar`, `ServerBanner`. Kopia zawiera też pliki v1 (`Main`, `Logo`), aby `canvas.json` był kompletny | https://claude.ai/artifact/797bBfb71u1nx9zeuwtdwV (strona „v2”) |
| `v3-local-packs/` | 2026-12-13 | Strona „v3 — paczki lokalne (0.6.0)”: V-12 kreator „Nowa paczka” (od zera: nazwa, ikona, loader Fabric/NeoForge/Forge/Vanilla, wersja MC; kopia paczki serwera z wyborem, co skopiować), Przegląd paczki lokalnej z menu (Duplikuj, Zmień nazwę i ikonę, Otwórz folder, Usuń), zakładka Mody z przełącznikami wyłączania, paskiem aktualizacji i wysuwanym panelem „Dodaj zawartość” (Modrinth: mody / resourcepacki / shadery, zależności), okna usuwania i zmiany nazwy/ikony, „Teraz online” z dopiskiem „(własna)”. Komponenty: nowy `LocalBanner`, `Sidebar` z opcjonalną sekcją paczek lokalnych (prop `local`). Kopia zawiera tylko pliki v3 + `TitleBar`; pozostałe w `v2-views/` | https://claude.ai/artifact/797bBfb71u1nx9zeuwtdwV (strona „v3”) |
| `v4-friends-packs/` | 2026-12-14 | Strona „v4 — paczki ze znajomymi (0.7.0)”, ADR-0016: menu paczki lokalnej z „Udostępnij znajomym…” i „Zaproponuj adminowi…”, okno udostępniania (wybór znajomych, co dostaną, ostrzeżenie o pominiętym pliku spoza Modrinth); Znajomi u odbiorcy z „Udostępnione Tobie” (Dodaj/Odrzuć, nowa wersja paczki) i podglądem przed dodaniem; paczka od znajomego z „Od: …” i propozycją aktualizacji kopii (zmiany, opcje dodatków i configów); propozycja dla admina + wynik `blopctl pack proposals`/`import` w terminalu. `LocalBanner` dostał prop `subtitle` (domyślnie jak w v3; kopia w `v3-local-packs/` też zaktualizowana). Notatka z 3 otwartymi pytaniami | https://claude.ai/artifact/797bBfb71u1nx9zeuwtdwV (strona „v4”) |

Dane na makietach (nazwy paczek, changelog, liczby) są **przykładowe**.

W v2 obowiązuje słownictwo UI „Serwer” zamiast „paczka”. Makieta v1 (`Main`) zostaje jako historyczna.
