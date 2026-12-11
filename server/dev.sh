#!/usr/bin/env bash
# Development stack helper (R-19). Everything runs locally on *.localhost; no real infrastructure needed.
#   ./dev.sh up        start Caddy + Drasl (https://auth.localhost, https://packs.localhost)
#   ./dev.sh game      also start the test Minecraft server (localhost:25565) with authlib-injector
#   ./dev.sh seed      create the admin account and an invite code (writes data/dev-seed.json)
#   ./dev.sh ca        export Caddy's local root CA to data/caddy-root.crt (for curl/launcher)
#   ./dev.sh smoke     end-to-end check of registration/login/packs through TLS (spike S-1)
#   ./dev.sh down      stop everything;   ./dev.sh reset   stop and delete data/ and volumes
#   ./dev.sh <any docker compose args>
set -euo pipefail
cd "$(dirname "$0")"
dc() { docker compose --env-file .env.dev -f compose.yaml -f compose.dev.yaml "$@"; }

case "${1:-}" in
  up)    scripts/init.sh .env.dev; dc up -d caddy drasl ;;
  game)  scripts/init.sh .env.dev; dc --profile game up -d ;;
  seed)  node seed/seed.ts ;;
  smoke) [[ -f data/caddy-root.crt ]] || "$0" ca >/dev/null; NODE_EXTRA_CA_CERTS=data/caddy-root.crt node seed/smoke.ts ;;
  ca)    dc cp caddy:/data/caddy/pki/authorities/local/root.crt data/caddy-root.crt && echo "data/caddy-root.crt" ;;
  down)  dc --profile game down ;;
  reset) dc --profile game down -v; docker run --rm -v "$PWD/data:/d" alpine sh -c 'rm -rf /d/* /d/.[!.]*' ;;
  "")    sed -n '2,10p' "$0" ;;
  *)     dc "$@" ;;
esac
