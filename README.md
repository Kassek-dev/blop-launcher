# Blop Launcher

Launcher do **Minecraft: Java Edition** dla grupy znajomych: instalujesz, logujesz się (konto Microsoft lub
offline), wybierasz paczkę modów i grasz. Paczki są definiowane na serwerze właściciela, a mody pobierane z
Modrinth / CurseForge. Launcher sam się aktualizuje z GitHub Releases.

## Instalacja

- **Windows**: `Blop.Launcher_*_x64-setup.exe` z [najnowszego wydania](https://github.com/Kassek-dev/blop-launcher/releases/latest)
  (SmartScreen: „Więcej informacji” → „Uruchom mimo to”).
- **Linux** (każda dystrybucja, x86_64) — w terminalu:
  ```bash
  curl -fsSL https://github.com/Kassek-dev/blop-launcher/releases/latest/download/install-launcher.sh | bash
  ```
  Launcher pojawi się w menu aplikacji i będzie się sam aktualizował. Odinstalowanie: to samo polecenie z
  `bash -s -- --uninstall` (dane gry zostają; `--uninstall --purge` usuwa też je).

## Repozytorium

- [app/](app/README.md) — launcher (Tauri 2 + Svelte 5 + Rust)
- [server/](server/README.md) — stack serwera; lokalnie: `server/dev.sh up`
- [server/blopctl/](server/blopctl/) — program serwera: instalacja, paczki (`blopctl pack`), serwer gry

- [CLAUDE.md](CLAUDE.md) — jak działa projekt i zasady pracy
- [TODO.md](TODO.md) — etapy i postęp
- [CHANGES.md](CHANGES.md) — dziennik zmian
- [wiki/](wiki/README.md) — baza wiedzy (Minecraft, modding, design, architektura)
