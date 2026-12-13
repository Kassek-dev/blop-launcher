#!/usr/bin/env bash
# Production rehearsal on this machine (wiki/08-architecture/deployment.md): the production compose file and ./prod.sh,
# with DOMAIN=prod.localhost (Caddy's local CA), its own Docker project and data-rehearsal/ — the dev stack stays intact.
#   ./rehearsal.sh <prod.sh command>   e.g. init, up, status, admin, keygen, pb …, backup, restore <file>, down
#   ./rehearsal.sh ca                  export the local CA → data-rehearsal/caddy-root.crt (curl, launcher BLOP_EXTRA_CA_FILE)
#   ./rehearsal.sh clean               stop and delete data-rehearsal/, backups-rehearsal/ and the project's volumes
# Ports 80/443 are shared with the dev stack: `./dev.sh down` first (its data stays), `./dev.sh up` afterwards.
set -euo pipefail
cd "$(dirname "$0")"
export BLOP_ENV=.env.rehearsal BLOP_PROJECT=blop-rehearsal DATA_DIR=./data-rehearsal BACKUP_DIR=./backups-rehearsal BLOP_NO_PULL=1
[[ -f data-rehearsal/caddy-root.crt ]] && export CURL_CA=data-rehearsal/caddy-root.crt

case "${1:-}" in
  ca)
    docker compose -p blop-rehearsal --env-file .env.rehearsal -f compose.yaml \
      cp caddy:/data/caddy/pki/authorities/local/root.crt data-rehearsal/caddy-root.crt
    echo data-rehearsal/caddy-root.crt ;;
  clean)
    docker compose -p blop-rehearsal --env-file .env.rehearsal -f compose.yaml down -v
    docker run --rm -v "$PWD:/s" alpine:3.22 rm -rf /s/data-rehearsal /s/backups-rehearsal
    rm -rf data-rehearsal.before-restore-* 2>/dev/null || docker run --rm -v "$PWD:/s" alpine:3.22 sh -c 'rm -rf /s/data-rehearsal.before-restore-*' ;;
  "")
    sed -n '2,8p' "$0" ;;
  *)
    exec ./prod.sh "$@" ;;
esac
