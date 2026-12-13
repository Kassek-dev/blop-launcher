# Blop Launcher

Launcher do **Minecraft: Java Edition** dla grupy znajomych: instalujesz, logujesz się (konto Microsoft lub
offline), wybierasz paczkę modów i grasz. Paczki są definiowane na serwerze właściciela, a mody pobierane z
Modrinth / CurseForge. Launcher sam się aktualizuje z GitHub Releases.

> 🚧 Etap 9 — wdrożenie (kamień M0: szkielet aplikacji, lokalny stack serwera, pack-builder). Gra jeszcze nie działa.

- [app/](app/README.md) — launcher (Tauri 2 + Svelte 5 + Rust)
- [server/](server/README.md) — stack serwera; lokalnie: `server/dev.sh up`
- [server/blopctl/](server/blopctl/) — program serwera: instalacja, paczki (`blopctl pack`), serwer gry

- [CLAUDE.md](CLAUDE.md) — jak działa projekt i zasady pracy
- [TODO.md](TODO.md) — etapy i postęp
- [CHANGES.md](CHANGES.md) — dziennik zmian
- [wiki/](wiki/README.md) — baza wiedzy (Minecraft, modding, design, architektura)
