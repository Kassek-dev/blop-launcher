#!/usr/bin/env bash
# Production stack helper (wiki/08-architecture/deployment.md). Run on the server VM from a clone of the repo.
#   ./prod.sh init              check .env, prepare data/ (folders, Drasl config, secrets 0700)
#   ./prod.sh up                build and start Caddy + Drasl + blop-hub
#   ./prod.sh status            containers and HTTPS checks of auth./packs./hub.
#   ./prod.sh admin             first start: registration link for the admin account (from Drasl's log)
#   ./prod.sh keygen            catalog signing key (once!) → prints the public key for GitHub BLOP_CATALOG_PUBKEYS
#   ./prod.sh pb <args>         pack-builder: init/add/update/release/verify/list (e.g. ./prod.sh pb release survival)
#   ./prod.sh reports [N] | report <CODE>   crash reports sent from launchers
#   ./prod.sh backup            consistent backup of data/ (+ .env) → backups/blop-<date>.tar.gz, keeps BACKUP_KEEP (14)
#   ./prod.sh restore <file>    stop, move data/ aside, unpack the backup, start again
#   ./prod.sh update            git pull, rebuild, pull pinned images, restart (data stays)
#   ./prod.sh logs [service] | down | <any docker compose args>
# Env: BLOP_ENV (.env), BLOP_PROJECT (blop), DATA_DIR (./data), BACKUP_DIR (./backups), BACKUP_KEEP (14).
# .env: DOMAIN, DRASL_ADMIN; optional BEHIND_PROXY=127.0.0.1:8480 when another proxy owns 80/443 (compose.proxy.yaml).
set -euo pipefail
cd "$(dirname "$0")"

env_file="${BLOP_ENV:-.env}"
project="${BLOP_PROJECT:-blop}"
export DATA_DIR="${DATA_DIR:-./data}"
export HUB_USER="${HUB_USER:-$(id -u):$(id -g)}"
backups="${BACKUP_DIR:-./backups}"
compose_files=(-f compose.yaml)
dc() { docker compose -p "$project" --env-file "$env_file" "${compose_files[@]}" "$@"; }

need_env() {
  [[ -f "$env_file" ]] || { echo "missing $env_file: cp .env.example $env_file and set DOMAIN" >&2; exit 1; }
  set -a; source "$env_file"; set +a
  [[ "${DOMAIN:-}" && "$DOMAIN" != "example.com" ]] || { echo "set DOMAIN in $env_file" >&2; exit 1; }
  # Another proxy terminates TLS on this machine: our Caddy serves plain HTTP on BEHIND_PROXY (compose.proxy.yaml).
  [[ -z "${BEHIND_PROXY:-}" ]] || compose_files+=(-f compose.proxy.yaml)
}

# Data written by containers belongs to root (Drasl): archive and unpack inside a container.
in_box() { docker run --rm -v "$(realpath "$DATA_DIR"):/d" -v "$(realpath "$backups"):/b" alpine:3.22 sh -c "$1"; }

case "${1:-}" in
  init)
    need_env
    scripts/init.sh "$env_file"
    [[ -f "$DATA_DIR/secrets/catalog-signing.key" ]] || echo "next: ./prod.sh up, ./prod.sh admin, ./prod.sh keygen"
    ;;
  up)
    need_env
    scripts/init.sh "$env_file" >/dev/null
    dc up -d --build caddy drasl hub
    ;;
  status)
    need_env
    dc ps
    for host in auth packs hub; do
      path=/; [[ $host == hub ]] && path=/healthz; [[ $host == packs ]] && path=/catalog.json
      code=$(curl -s -o /dev/null -w '%{http_code}' ${CURL_CA:+--cacert "$CURL_CA"} "https://$host.$DOMAIN$path" || true)
      echo "https://$host.$DOMAIN$path → $code"
    done
    ;;
  admin)
    need_env
    # First start, no users: "No users found! Here's an invite URL: https://auth.<domain>/web/registration?invite=<code>"
    link=$(dc logs drasl 2>/dev/null | grep -oE 'https://[^ "]*registration\?invite=[A-Za-z0-9]+' | head -1 || true)
    if [[ -n "$link" ]]; then
      echo "Open and register the admin account \"$DRASL_ADMIN\" (one-time link): $link"
    else
      echo "No invite link in Drasl's log (admin exists already?). Invites for players: https://auth.$DOMAIN/web/admin"
    fi
    ;;
  keygen)
    need_env
    if [[ -f "$DATA_DIR/secrets/catalog-signing.key" ]]; then
      echo "catalog key exists already (launchers trust it; do not replace it). Public key:"
    else
      dc --profile tools run --rm --build --user "$HUB_USER" pack-builder keygen >/dev/null
      echo "catalog key created in $DATA_DIR/secrets (back it up: ./prod.sh backup). Public key:"
    fi
    grep -v '^#' "$DATA_DIR/secrets/catalog-signing.pub"
    echo "→ GitHub: Settings → Variables → BLOP_CATALOG_PUBKEYS; BLOP_CATALOG_URL=https://packs.$DOMAIN/catalog.json"
    ;;
  pb)
    need_env
    shift
    dc --profile tools run --rm --build --user "$HUB_USER" pack-builder "$@"
    ;;
  reports) need_env; dc exec hub node src/cli.ts reports "${2:-20}" ;;
  report)  need_env; dc exec hub node src/cli.ts report "${2:?usage: prod.sh report <CODE>}" ;;
  backup)
    need_env
    mkdir -p "$backups"
    name="blop-$(date +%Y%m%d-%H%M%S).tar.gz"
    cp "$env_file" "$DATA_DIR/env.backup"
    # SQLite files of Drasl and the hub are consistent only while nobody writes: stop both for a few seconds.
    # Caddy keeps serving packs; launchers retry sign-in and presence on their own.
    dc stop drasl hub >/dev/null 2>&1 || true
    trap 'dc start drasl hub >/dev/null 2>&1 || true' EXIT
    in_box "tar czf /b/$name -C /d env.backup drasl hub secrets packs-src public && chown $(id -u):$(id -g) /b/$name && chmod 600 /b/$name"
    dc start drasl hub >/dev/null
    trap - EXIT
    rm -f "$DATA_DIR/env.backup"
    ls -1t "$backups"/blop-*.tar.gz | tail -n +$((${BACKUP_KEEP:-14} + 1)) | xargs -r rm -f
    echo "$backups/$name ($(du -h "$backups/$name" | cut -f1)); contains the catalog signing key — keep a copy off this machine"
    ;;
  restore)
    need_env
    file="${2:?usage: prod.sh restore <backup.tar.gz>}"
    [[ -f "$file" ]] || { echo "no such file: $file" >&2; exit 1; }
    tar tzf "$file" secrets/catalog-signing.key >/dev/null 2>&1 || { echo "not a Blop backup: $file" >&2; exit 1; }
    dc down
    aside="$DATA_DIR.before-restore-$(date +%Y%m%d-%H%M%S)"
    [[ -d "$DATA_DIR" ]] && mv "$DATA_DIR" "$aside" && echo "previous data moved to $aside"
    mkdir -p "$DATA_DIR" "$backups"
    cp "$file" "$backups/.restore.tar.gz"
    in_box "tar xzf /b/.restore.tar.gz -C /d && rm /b/.restore.tar.gz"
    [[ -f "$DATA_DIR/env.backup" ]] && ! cmp -s "$DATA_DIR/env.backup" "$env_file" &&
      echo "note: $env_file differs from the one in the backup ($DATA_DIR/env.backup)"
    "$0" up
    ;;
  update)
    need_env
    [[ -n "${BLOP_NO_PULL:-}" ]] || git pull --ff-only
    scripts/init.sh "$env_file" >/dev/null
    dc pull caddy drasl
    dc up -d --build caddy drasl hub
    dc --profile tools build pack-builder
    docker image prune -f >/dev/null
    ;;
  logs) need_env; dc logs --tail 200 -f ${2:+"$2"} ;;
  down) need_env; dc down ;;
  "")   sed -n '2,15p' "$0" ;;
  *)    need_env; dc "$@" ;;
esac
