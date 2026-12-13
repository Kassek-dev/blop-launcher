#!/bin/sh
# Blop server installer (ADR-0011): downloads blopctl from GitHub Releases, verifies it and starts the setup wizard.
#   curl -fsSL https://github.com/Kassek-dev/blop-launcher/releases/latest/download/install.sh | sudo sh
# Options (after "sh -s --"): --version X.Y.Z, --no-setup, and any "blopctl setup" flags (e.g. --domain bloppo.pl).
# Env: BLOP_VERSION (= --version), BLOP_INSTALL_DIR (default /usr/local/bin), BLOP_BASE_URL (tests: folder with the files).
set -eu

REPO="Kassek-dev/blop-launcher"
version="${BLOP_VERSION:-}"
dir="${BLOP_INSTALL_DIR:-/usr/local/bin}"
run_setup=1
setup_args=""

while [ $# -gt 0 ]; do
  case "$1" in
    --version) version="${2:?--version needs a value}"; shift 2 ;;
    --no-setup) run_setup=0; shift ;;
    *) setup_args="$setup_args $(printf '%s' "$1" | sed "s/'/'\\\\''/g; s/^/'/; s/$/'/")"; shift ;;
  esac
done

say() { printf '%s\n' "$*"; }
die() { printf 'błąd: %s\n' "$*" >&2; exit 1; }

[ "$(uname -s)" = "Linux" ] || die "serwer Blop działa na Linuksie"
[ "$(id -u)" = "0" ] || [ -n "${BLOP_ROOT:-}" ] || die "uruchom jako root: curl -fsSL …/install.sh | sudo sh"
case "$(uname -m)" in
  x86_64 | amd64) arch=x86_64 ;;
  aarch64 | arm64) arch=aarch64 ;;
  *) die "nieobsługiwana architektura $(uname -m) (x86_64 albo aarch64)" ;;
esac
command -v sha256sum >/dev/null 2>&1 || die "brak sha256sum (pakiet coreutils)"

if command -v curl >/dev/null 2>&1; then
  fetch() { curl -fsSL --retry 3 -o "$2" "$1"; }
elif command -v wget >/dev/null 2>&1; then
  fetch() { wget -q -O "$2" "$1"; }
else
  die "potrzebny curl albo wget"
fi

if [ -n "${BLOP_BASE_URL:-}" ]; then
  base="$BLOP_BASE_URL"
elif [ -n "$version" ]; then
  base="https://github.com/$REPO/releases/download/v${version#v}"
else
  base="https://github.com/$REPO/releases/latest/download"
fi

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT INT TERM
asset="blopctl-$arch-linux"

say "→ pobieram $asset${version:+ $version}…"
fetch "$base/$asset" "$tmp/$asset" || die "nie mogę pobrać $base/$asset"
fetch "$base/SHA256SUMS" "$tmp/SHA256SUMS" || die "nie mogę pobrać SHA256SUMS"
fetch "$base/SHA256SUMS.sig" "$tmp/SHA256SUMS.sig" || die "nie mogę pobrać SHA256SUMS.sig"

# 1. checksum in sh, 2. the signature of SHA256SUMS by blopctl itself (Ed25519 key compiled in).
(cd "$tmp" && grep " $asset\$" SHA256SUMS | sha256sum -c --status) || die "suma kontrolna $asset się nie zgadza"
chmod 755 "$tmp/$asset"
"$tmp/$asset" self-verify "$tmp/SHA256SUMS" "$tmp/SHA256SUMS.sig" || die "podpis wydania nieprawidłowy — przerywam"

mkdir -p "$dir"
install -m 755 "$tmp/$asset" "$dir/blopctl"
say "✓ zainstalowano $dir/blopctl ($("$dir/blopctl" --version))"

if [ "$run_setup" = 1 ]; then
  if [ -e /etc/blop/blop.toml ]; then
    say "serwer jest już skonfigurowany — stan: blopctl status, aktualizacja usług: blopctl config apply --pull"
  elif (: </dev/tty) 2>/dev/null; then
    # curl | sh leaves stdin on the pipe: the wizard reads answers from the terminal.
    eval "exec \"$dir/blopctl\" setup $setup_args" </dev/tty
  else
    eval "exec \"$dir/blopctl\" setup $setup_args"
  fi
else
  say "dalej: sudo blopctl setup"
fi
