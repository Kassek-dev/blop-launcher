#!/usr/bin/env bash
# Development stack helper (R-19). Everything runs locally on *.localhost; no real infrastructure needed.
#   ./dev.sh up        start Caddy + Drasl (https://auth.localhost, https://packs.localhost)
#   ./dev.sh game      also start the test Minecraft server (localhost:25565) with authlib-injector
#   ./dev.sh seed      create the admin account and an invite code (writes data/dev-seed.json)
#   ./dev.sh invite    print a new registration link (needs seed)
#   ./dev.sh ca        export Caddy's local root CA to data/caddy-root.crt (curl/launcher HTTP) and
#                      data/dev-truststore.p12 (Java truststore for the game client, BLOP_JAVA_TRUSTSTORE)
#   ./dev.sh pack <args> | announce <args>   blopctl pack/announce on data/ (keygen, init, add, release…; builds blopctl)
#   ./dev.sh reports [N] | report <CODE>   crash reports sent from launchers (blop-hub, ADR-0009)
#   ./dev.sh smoke     end-to-end check of registration/login/packs through TLS (spike S-1)
#   ./dev.sh down      stop everything;   ./dev.sh reset   stop and delete data/ and volumes
#   ./dev.sh <any docker compose args>
set -euo pipefail
cd "$(dirname "$0")"
export HUB_USER="${HUB_USER:-$(id -u):$(id -g)}"
dc() { docker compose --env-file .env.dev -f compose.yaml -f compose.dev.yaml "$@"; }

case "${1:-}" in
  up)    scripts/init.sh .env.dev; dc up -d --build caddy drasl hub ;;
  game)  scripts/init.sh .env.dev; dc --profile game up -d ;;
  seed)  node seed/seed.ts ;;
  invite) [[ -f data/caddy-root.crt ]] || "$0" ca >/dev/null
         token=$(node -e 'console.log(JSON.parse(require("fs").readFileSync("data/dev-seed.json")).admin.apiToken)')
         curl -fsS --cacert data/caddy-root.crt -X POST -H "Authorization: Bearer $token" https://auth.localhost/drasl/api/v3/invites |
           node -e 'let b="";process.stdin.on("data",d=>b+=d).on("end",()=>console.log(JSON.parse(b).url))' ;;
  smoke) [[ -f data/caddy-root.crt ]] || "$0" ca >/dev/null; NODE_EXTRA_CA_CERTS=data/caddy-root.crt node seed/smoke.ts ;;
  ca)    dc cp caddy:/data/caddy/pki/authorities/local/root.crt data/caddy-root.crt
         docker run --rm --user "$(id -u):$(id -g)" -v "$PWD/data:/d" --entrypoint sh itzg/minecraft-server:java21 -c \
           'cp "$(dirname "$(dirname "$(readlink -f "$(command -v java)")")")/lib/security/cacerts" /d/dev-truststore.p12 &&
            chmod 644 /d/dev-truststore.p12 &&
            keytool -importcert -noprompt -alias caddy-local -file /d/caddy-root.crt -keystore /d/dev-truststore.p12 -storepass changeit >/dev/null'
         echo "data/caddy-root.crt data/dev-truststore.p12" ;;
  pack|announce) exec scripts/pack.sh data localhost "$@" ;;
  reports) dc exec hub node src/cli.ts reports "${2:-20}" ;;
  report)  dc exec hub node src/cli.ts report "${2:?usage: dev.sh report <CODE>}" ;;
  down)  dc --profile game down ;;
  reset) dc --profile game down -v; docker run --rm -v "$PWD/data:/d" alpine sh -c 'rm -rf /d/* /d/.[!.]*' ;;
  "")    sed -n '2,14p' "$0" ;;
  *)     dc "$@" ;;
esac
