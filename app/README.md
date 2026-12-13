# app/ — Blop Launcher (Tauri 2 + Svelte 5 + Rust)

Struktura i zasady: [wiki/08-architecture/app-structure.md](../wiki/08-architecture/app-structure.md).

```
crates/blop-core/   logika launchera bez Tauri (M0: paths, events, error, packs: typy kontraktu + podpis Ed25519)
src-tauri/          powłoka Tauri: komendy (tauri-specta → src/lib/api/bindings.ts), stan, pluginy
src/                UI Svelte 5: design (tokens.css z tools/design_tokens.py, fonty lokalne), i18n PL/EN, komponenty
```

## Komendy
```bash
npm ci
npm run tauri dev                      # aplikacja w trybie dev (Vite na :1420)
npm run check && npm test              # svelte-check + vitest
cargo test -p blop-core                # testy rdzenia + kontraktowe (schemas/examples)
cargo test -p blop-launcher            # regeneruje src/lib/api/bindings.ts
cargo clippy --workspace --all-targets -- -D warnings
npx tauri build --debug --no-bundle    # binarka bez instalatora
python3 ../tools/design_tokens.py      # po zmianie wiki/05-design/design-tokens.json
```

Konfiguracja builda (`src-tauri/build.rs`): `BLOP_CATALOG_URL` (domyślnie `https://packs.localhost/catalog.json`) i
`BLOP_CATALOG_PUBKEYS` (base64, po przecinku; domyślnie klucz z `server/data/secrets/catalog-signing.pub` po `server/dev.sh pack keygen`).
`BLOP_DATA_DIR` w czasie działania nadpisuje folder danych.

Linux: wymaga `webkit2gtk-4.1` (Arch: `webkit2gtk-4.1`, Debian/Ubuntu: `libwebkit2gtk-4.1-dev`).
