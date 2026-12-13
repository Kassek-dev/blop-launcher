#!/usr/bin/env bash
# `blopctl pack|announce` on a local data folder, without installing blopctl (dev.sh, prod.sh, rehearsal.sh).
#   scripts/pack.sh <data-dir> <domain> pack|announce <args…>
# Builds server/blopctl (cargo) unless BLOPCTL_BIN points at a binary; runs as the current user, like the
# containers did (HUB_USER). Files: <data-dir>/packs-src, public, secrets.
set -euo pipefail
data="${1:?usage: pack.sh <data-dir> <domain> pack|announce <args…>}"
domain="${2:?domain}"
shift 2
[[ "$(id -u)" != 0 ]] || { echo "pack.sh: run as a normal user (the data folders belong to it), not root" >&2; exit 1; }
here="$(cd "$(dirname "$0")/.." && pwd)"
bin="${BLOPCTL_BIN:-}"
if [[ -z "$bin" ]]; then
  cargo build -q --manifest-path "$here/blopctl/Cargo.toml"
  bin="$here/blopctl/target/debug/blopctl"
fi
mkdir -p "$data/packs-src" "$data/public" "$data/secrets"
chmod 700 "$data/secrets"
data="$(cd "$data" && pwd)"
# The same JSON the root blopctl hands to its unprivileged child (server/blopctl/src/pack/mod.rs).
BLOPCTL_PACK_ENV="$(python3 -I -c 'import json,sys; d,h=sys.argv[1:]; print(json.dumps({
  "src": d+"/packs-src", "public": d+"/public", "secrets": d+"/secrets",
  "public_url": "https://packs."+h, "auth_url": "https://auth."+h, "hub_url": "https://hub."+h}))' "$data" "$domain")"
export BLOPCTL_PACK_ENV
exec "$bin" "$@"
