#!/usr/bin/env bash
# Prepare server/data/ for the stack: folders, Drasl config from template, secrets folder (0700).
# Usage: scripts/init.sh <env-file>   (e.g. .env for production, .env.dev for development)
set -euo pipefail
cd "$(dirname "$0")/.."

env_file="${1:-.env}"
[[ -f "$env_file" ]] || { echo "missing $env_file (copy .env.example)" >&2; exit 1; }
set -a; source "$env_file"; set +a
: "${DOMAIN:?DOMAIN not set in $env_file}"
: "${DRASL_ADMIN:?DRASL_ADMIN not set in $env_file}"

data="${DATA_DIR:-./data}"
mkdir -p "$data/public" "$data/packs-src" "$data/drasl/state" "$data/game" "$data/hub"
mkdir -p -m 700 "$data/secrets"

sed -e "s/@DOMAIN@/${DOMAIN}/g" -e "s/@DRASL_ADMIN@/${DRASL_ADMIN}/g" \
  drasl/config.toml.tmpl > "$data/drasl/config.toml"

echo "$data ready for DOMAIN=${DOMAIN}"
