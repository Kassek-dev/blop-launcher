#!/usr/bin/env bash
# CI check of install-launcher.sh with a fake AppImage in a throwaway HOME (no network, no FUSE).
set -euo pipefail
script="$(cd "$(dirname "$0")" && pwd)/install-launcher.sh"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
export HOME="$work/home"
unset XDG_DATA_HOME XDG_CACHE_HOME
mkdir -p "$HOME"
# Fake AppImage: answers --appimage-extract like the real runtime (squashfs-root/ in the current folder).
cat >"$work/fake.AppImage" <<'FAKE'
#!/bin/sh
[ "$1" = --appimage-extract ] || exit 0
for s in 32x32 128x128 256x256@2; do mkdir -p "squashfs-root/usr/share/icons/hicolor/$s/apps"
  printf png >"squashfs-root/usr/share/icons/hicolor/$s/apps/blop-launcher.png"; done
FAKE
chmod +x "$work/fake.AppImage"

grep -q Zainstalowano <<<"$(BLOP_APPIMAGE="$work/fake.AppImage" bash "$script")"
s="$HOME/.local/share"
cmp "$work/fake.AppImage" "$HOME/.local/opt/blop-launcher/blop-launcher.AppImage"
test -x "$HOME/.local/opt/blop-launcher/blop-launcher.AppImage"
test "$(readlink "$HOME/.local/bin/blop-launcher")" = "$HOME/.local/opt/blop-launcher/blop-launcher.AppImage"
test -f "$s/icons/hicolor/32x32/apps/blop-launcher.png"
test -f "$s/icons/hicolor/128x128/apps/blop-launcher.png"
test ! -e "$s/icons/hicolor/256x256@2"
png="$(dirname "$script")/../src-tauri/icons/icon.png"
cmp "$png" "$HOME/.local/opt/blop-launcher/blop-launcher.png"
cmp "$png" "$s/icons/hicolor/512x512/apps/blop-launcher.png"
grep -qx "Icon=$HOME/.local/opt/blop-launcher/blop-launcher.png" "$s/applications/blop-launcher.desktop"
test ! -e "$s/icons/hicolor/icon-theme.cache"
grep -q '^StartupWMClass=blop-launcher$' "$s/applications/blop-launcher.desktop"
grep -q '^MimeType=x-scheme-handler/blop;$' "$s/applications/blop-launcher.desktop"
if command -v desktop-file-validate >/dev/null; then desktop-file-validate "$s/applications/blop-launcher.desktop"; fi
grep -q Zaktualizowano <<<"$(BLOP_APPIMAGE="$work/fake.AppImage" bash "$script")"

# An AppImage that cannot be unpacked still gets its icon.
printf '#!/bin/sh\nexit 1\n' >"$work/broken.AppImage"
rm "$HOME/.local/opt/blop-launcher/blop-launcher.png"
BLOP_APPIMAGE="$work/broken.AppImage" bash "$script" >/dev/null
cmp "$png" "$HOME/.local/opt/blop-launcher/blop-launcher.png"

# Uninstall keeps game data; --purge without the confirmation keeps it too.
mkdir -p "$s/blop-launcher/instances"
grep -q odinstalowany <<<"$(bash "$script" --uninstall)"
test ! -e "$HOME/.local/opt/blop-launcher" && test ! -e "$HOME/.local/bin/blop-launcher"
test ! -e "$s/applications/blop-launcher.desktop" && test ! -e "$s/icons/hicolor/32x32/apps/blop-launcher.png"
test -d "$s/blop-launcher/instances"
if (exec </dev/null; setsid bash "$script" --uninstall --purge) 2>/dev/null; then :; fi
test -d "$s/blop-launcher/instances"
# Refuses root and unknown options.
! bash "$script" --nope 2>/dev/null
echo "install-launcher.sh OK"
