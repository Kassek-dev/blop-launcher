---
id: mc-logs-crashes
title: Logi i awarie gry
category: minecraft
status: draft
updated: 2026-12-14
depends_on: [mc-launch-process, mc-game-files]
related: [mc-java-runtime, mod-loaders, instance-settings, views, features, ADR-0009, blopctl, secrets-storage]
sources: [https://minecraft.wiki/w/Crash, https://minecraft.wiki/w/.minecraft, https://minecraft.wiki/w/Client.json, https://piston-data.mojang.com/v1/objects/39384bd14c0606d812afec88d8aff595b2587dd9/client-1.21.2.xml, https://docs.oracle.com/en/java/javase/21/troubleshoot/fatal-error-log.html, https://docs.oracle.com/en/java/javase/21/troubleshoot/troubleshooting-memory-leaks.html, https://docs.oracle.com/en/java/javase/21/docs/api/java.base/java/lang/UnsupportedClassVersionError.html, https://github.com/FabricMC/fabric-loader/blob/master/src/main/resources/net/fabricmc/loader/Messages.properties, https://github.com/neoforged/FancyModLoader/blob/main/loader/src/main/resources/net/neoforged/fml/startup/log4j2.xml, https://github.com/SpongePowered/Mixin/blob/master/src/main/java/org/spongepowered/asm/mixin/transformer/MixinProcessor.java]
---

# Logi i awarie gry

> **TL;DR:** Gra pisze `logs/latest.log` (Log4j2, archiwa `.log.gz`), raporty `crash-reports/crash-*.txt`, a twarde awarie
> JVM — `hs_err_pid<pid>.log` w katalogu roboczym. Launcher przechwytuje stdout/stderr do `<data>/logs/game-<pack>.log`
> (token zamaskowany, XML Log4j zamieniony na linie jak w `latest.log`), własne zdarzenia pisze do
> `<data>/logs/launcher.log` (0.8.0), po niezerowym kodzie wyjścia szuka przyczyny (RAM / mody / Java / grafika) w crash-reporcie i logu
> (V-09) i na życzenie gracza wysyła log + raport do blop-hub (F-26), który admin czyta przez `blopctl reports`/`report`.

## Kontekst

Grupa znajomych nie będzie czytać stack trace'ów. Okno awarii ([V-09](../07-product/views.md)) ma powiedzieć „co
zrobić”, a gdy to nie wystarczy — dać adminowi log jednym kliknięciem ([F-26](../07-product/features.md), R-17).
Do tego trzeba wiedzieć, gdzie gra i JVM zapisują ślady i jakie komunikaty wskazują przyczynę.

## Szczegóły

### Gdzie powstają logi (katalog gry = `gameDir` instancji)

| Plik | Kto pisze | Uwagi |
|------|-----------|-------|
| `logs/latest.log` | Log4j2 gry | wzorzec `[%d{HH:mm:ss}] [%t/%level]: %msg{nolookups}%n`; rotacja przy starcie/dziennie do `logs/%d{yyyy-MM-dd}-%i.log.gz` (konfiguracja `client-1.21.2.xml`) |
| stdout gry | Log4j2 gry | przy konfiguracji z wersji vanilla — **`LegacyXMLLayout`** (zdarzenia `<log4j:Event …>` z CDATA), przeznaczone dla ekranu logów launchera |
| `logs/debug.log` | NeoForge (FML) | osobny appender `DebugFile` (`logs/debug-%i.log.gz`); `latest.log` też jest pisany ([FML log4j2.xml](https://github.com/neoforged/FancyModLoader/blob/main/loader/src/main/resources/net/neoforged/fml/startup/log4j2.xml)) |
| `crash-reports/crash-<data>-client.txt` | handler awarii gry | gdy gra sama złapie wyjątek; nagłówek z „witty comment” ([Crash](https://minecraft.wiki/w/Crash)) |
| `hs_err_pid<pid>.log` | JVM (fatal error) | w **katalogu roboczym**, a gdy się nie da — w `/tmp` / `%TMP%`; ścieżkę zmienia `-XX:ErrorFile=…%p…`; sekcje: nagłówek (też na stdout), wątek, proces, system ([Oracle](https://docs.oracle.com/en/java/javase/21/troubleshoot/fatal-error-log.html)) |

- Konfigurację Log4j wskazuje pole `logging.client` w JSON wersji: `argument: "-Dlog4j.configurationFile=${path}"`,
  `file.id` = `client-1.7.xml` → `client-1.12.xml` (do 24w36a) → `client-1.21.2.xml` (od 24w37a), `type: log4j2-xml`
  ([Client.json](https://minecraft.wiki/w/Client.json)). Plik pobiera launcher i podaje ścieżkę w argumencie JVM.
- Minecraft.wiki ([.minecraft](https://minecraft.wiki/w/.minecraft)) pokazuje `logs/latest.log` i archiwa `.log.gz`,
  folder `debug/` (profiling) i `launcher_log.txt` oficjalnego launchera.
- Struktura crash-reportu (sekcje „Description”, „-- Head --”, „-- System Details --”) — z pamięci modelu,
  ⚠️ do weryfikacji (strona Crash jej nie opisuje).

### Typowe przyczyny i sygnatury

| Przyczyna | Sygnatura w logu / raporcie | Źródło |
|-----------|-----------------------------|--------|
| za mało RAM (heap) | `java.lang.OutOfMemoryError: Java heap space` (też `Metaspace`, `… Out of swap space?` dla pamięci natywnej) | [Oracle](https://docs.oracle.com/en/java/javase/21/troubleshoot/troubleshooting-memory-leaks.html) |
| `-Xmx` większe niż dostępna pamięć | `Could not reserve enough space for object heap`, `There is insufficient memory for the Java Runtime Environment` | ⚠️ do weryfikacji (komunikaty HotSpot, z pamięci) |
| zła Java | `java.lang.UnsupportedClassVersionError` („major and minor version numbers … not supported”); 1.16+ wymaga Javy 16/17/21/25 | [Oracle](https://docs.oracle.com/en/java/javase/21/docs/api/java.base/java/lang/UnsupportedClassVersionError.html), [Crash](https://minecraft.wiki/w/Crash) |
| konflikt / brak zależności (Fabric) | `Incompatible mods found!` + sekcja „A potential solution has been determined…” | [Messages.properties](https://github.com/FabricMC/fabric-loader/blob/master/src/main/resources/net/fabricmc/loader/Messages.properties) |
| konflikt / brak zależności (NeoForge/Forge) | `ModLoadingException`, `Missing or unsupported mandatory dependencies` | kod launchera (testy); ⚠️ do weryfikacji w źródłach FML |
| Mixin | `Mixin [<mixin>] from phase [<phase>] in config [<cfg>] FAILED during APPLY`; klasy `MixinApplyError`, `MixinTransformerError` | [MixinProcessor.java](https://github.com/SpongePowered/Mixin/blob/master/src/main/java/org/spongepowered/asm/mixin/transformer/MixinProcessor.java) |
| sterownik / OpenGL / crash natywny | `GLFW error`, `EXCEPTION_ACCESS_VIOLATION`, moduły sterowników (`nvoglv`, `atio6axx`, `ig9icd`) w `hs_err` | heurystyka; Crash wspomina problemy OpenGL kart Intel GMA |

Minecraft.wiki wymienia też przegrzewanie/uszkodzony sprzęt, antywirusy, ręczny crash F3+C; awarie JVM „nearly always
involve running out of RAM”.

### Jak to robi nasz launcher (kod)

- **Logowanie konfiguracji**: `blop-core/src/install.rs` pobiera plik `logging.client.file`, `launch/mod.rs` dodaje
  `-Dlog4j.configurationFile=<ścieżka>` — więc stdout gry jest w formacie XML (`LegacyXMLLayout`).
- **Przechwytywanie**: `launch/process.rs` — stdout+stderr → `<data>/logs/game-<pack>.log` (lokalne paczki:
  `game-local-<id>.log`); pierwsza linia to komenda z zamaskowanym tokenem (`display_masked`). Plik jest nadpisywany przy
  każdym starcie.
- **Analiza (V-09)**: `blop-core/src/crash.rs`, wołane w `src-tauri/src/commands/packs.rs::watch_game` tylko gdy kod
  wyjścia ≠ 0:
  - `newest_crash_report` — najnowszy `crash-reports/*.txt` z mtime ≥ start gry;
  - `read_tail` — ostatnie 256 KB logu i raportu; `hint` — pierwsza pasująca reguła w kolejności Memory → Java →
    Mods → Graphics (najpierw raport, potem log); `tail` — 80 ostatnich niepustych linii (≤ 400 znaków).
  - Wynik w zdarzeniu `GameExited.crash` → `CrashDialog.svelte`: komunikat `crash.hint.<code>`, porównanie RAM z
    zaleceniem paczki, końcówka logu (kopiuj), nazwa raportu, akcje (zmień RAM / napraw / zagraj ponownie).
- **Wysyłka (F-26)**: `commands/social.rs::crash_report_send` — do 900 KB logu i raportu (nazwa raportu walidowana:
  `crash-*.txt`, bez ścieżek), `scrub` zamienia `$HOME`/`%USERPROFILE%` na `~`, `POST /v1/reports` do blop-hub
  ([ADR-0009](../01-project/decisions/ADR-0009.md)) z tokenem Drasla; gracz dostaje kod zgłoszenia.
- **Hub** (`server/hub/src/hub.ts::report`): limit 1 MiB na tekst, 5 zgłoszeń/h na gracza, zapis
  `<code>.txt.gz` (`0600`) z metadanymi (paczka, wersja launchera, OS, kod wyjścia, hint), retencja 30 dni.
- **Admin**: `blopctl reports [N]` (ostatnie zgłoszenia) i `blopctl report <kod>` (szczegóły) — przez CLI huba
  ([blopctl](../08-architecture/blopctl.md)); lokalnie `server/dev.sh reports`.

### Luki zauważone przy porównaniu ze źródłami

- `hs_err_pid*.log` **nie jest** analizowany ani wysyłany — przy crashu natywnym (sterownik) zostaje tylko końcówka stdout.
- ✅ (0.8.0) Reguła `"Mixin apply failed"` nie występowała w źródłach Mixin; teraz launcher szuka `FAILED during APPLY`,
  `MixinApplyError`, `MixinTransformerError` (hint „mody”).
- ✅ (0.8.0) Końcówka logu w oknie awarii była XML-em Log4j (stdout). Teraz `launch::log4j::XmlLog` zamienia zdarzenia
  strumieniowo przy zapisie `game-<pack>.log` na `[HH:MM:SS] [wątek/POZIOM]: wiadomość` + stos wyjątku (czas lokalny,
  `]]]]><![CDATA[>` → `]]>`; niedokończone zdarzenie zrzucane przy końcu strumienia); inne linie bez zmian.
  Sprawdzone na prawdziwym logu NeoForge 1.21.1.
- ✅ (0.8.0) Brak pliku logu launchera (`tracing` bez subskrybenta — ostrzeżenia rdzenia przepadały). Teraz
  `<data>/logs/launcher.log` (poprzednie uruchomienie: `launcher.1.log`): zdarzenia `blop_core` i aplikacji od INFO,
  innych bibliotek od WARN, błędy komend (`AppError`, kod + komunikat), panic; bez tokenów.
- Reguła `"OpenGL"` jest szeroka — może dać fałszywy hint graficzny (dlatego Memory/Java/Mods są sprawdzane wcześniej).

## Wpływ na launcher

- Rozważyć `-XX:ErrorFile=<gameDir>/logs/hs_err_pid%p.log` albo wyszukiwanie `hs_err_pid*.log` w `gameDir` po starcie
  ≥ `started` i dołączanie go do analizy/zgłoszenia.
- Przy NeoForge `logs/debug.log` bywa pełniejszy niż `latest.log` — kandydat do wysyłki F-26.
- Tekst wysyłany do huba nie powinien zawierać tokenu ani ścieżek domowych — obecnie: maskowanie w pliku logu + `scrub`;
  crash-report gry nie zawiera argumentów gry ⚠️ do weryfikacji (sekcja JVM Flags pokazuje flagi JVM, nie `--accessToken`).

## Otwarte pytania

- [ ] Czy dołączać `hs_err_pid*.log` i `debug.log` (NeoForge) do zgłoszenia F-26 (rozmiar vs limit 1 MiB)?
- [x] Czy końcówka logu w V-09 ma pochodzić z `latest.log` zamiast XML ze stdout? → XML ze stdout zamieniany na czytelny
  format przy zapisie `game-<pack>.log` (2026-12-14, 0.8.0).
- [ ] Czy dodać hint „Mixin” jako osobną przyczynę, czy wliczać go do `mods`?
- [ ] Czy launcher ma rozpoznawać kod wyjścia przy zamknięciu przez gracza (np. kill z menedżera zadań), żeby nie pokazywać okna awarii?
- [ ] Retencja zgłoszeń 30 dni i limit 5/h — czy odpowiadają właścicielowi?

## Powiązane

- [Proces uruchamiania](mc-launch-process.md) — argumenty JVM, w tym `-Dlog4j.configurationFile`.
- [Pliki gry](mc-game-files.md) — katalog gry, `logs/`, `crash-reports/`.
- [Java runtime](mc-java-runtime.md) — dobór wersji Javy (przyczyna `UnsupportedClassVersionError`).
- [Loadery modów](../03-modding/mod-loaders.md) — Fabric / NeoForge / Forge i ich komunikaty błędów.
- [Ustawienia instancji](../04-launcher/instance-settings.md) — RAM i argumenty JVM (hint `memory`).
- [Widoki](../07-product/views.md) — V-09 okno awarii; [Funkcjonalności](../07-product/features.md) — F-23, F-26.
- [ADR-0009](../01-project/decisions/ADR-0009.md) — blop-hub i zgłoszenia awarii.
- [blopctl](../08-architecture/blopctl.md) — `blopctl reports` / `report`.
- [Przechowywanie tokenów i sekretów](../04-launcher/secrets-storage.md) — maskowanie tokenu w logach.
