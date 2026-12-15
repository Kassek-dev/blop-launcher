#!/usr/bin/env bash
# Blop Launcher for Linux: install, update or remove for the current user (no root, any distribution).
#
#   curl -fsSL https://github.com/Kassek-dev/blop-launcher/releases/latest/download/install-launcher.sh | bash
#   bash install-launcher.sh [--uninstall [--purge]]
#
# Puts the AppImage in ~/.local/opt/blop-launcher/, a menu entry and icons in ~/.local/share, and the
# `blop-launcher` command in ~/.local/bin. The launcher then updates itself (AppImage updater, ADR-0008);
# running this again repairs or updates the install. --uninstall keeps the game data (worlds, settings,
# accounts); --purge deletes it as well, after asking.
# Env: BLOP_APPIMAGE=<file> installs a local AppImage instead of downloading (tests, offline);
#      BLOP_REPO=<owner/name> another GitHub repository (forks).
set -euo pipefail

repo="${BLOP_REPO:-Kassek-dev/blop-launcher}"
data_home="${XDG_DATA_HOME:-$HOME/.local/share}"
opt="$HOME/.local/opt/blop-launcher"
appimage="$opt/blop-launcher.AppImage"
icon_file="$opt/blop-launcher.png"
bin="$HOME/.local/bin/blop-launcher"
apps="$data_home/applications"
desktop="$apps/blop-launcher.desktop"
icons="$data_home/icons/hicolor"
id="io.github.kassek-dev.blop-launcher"
tmp=""

say()  { printf '\033[1;32m›\033[0m %s\n' "$*"; }
warn() { printf '\033[1;33m!\033[0m %s\n' "$*" >&2; }
die()  { printf '\033[1;31m✗\033[0m %s\n' "$*" >&2; exit 1; }

refresh_menus() {
  command -v update-desktop-database >/dev/null && update-desktop-database -q "$apps" 2>/dev/null || true
  # Only refresh a cache that is already there: a new one would hide icons other programs add later.
  if [[ -f "$icons/icon-theme.cache" ]] && command -v gtk-update-icon-cache >/dev/null; then
    gtk-update-icon-cache -q -f -t "$icons" 2>/dev/null || true
  elif [[ -d "$icons" ]]; then
    touch "$icons"
  fi
}

# app/src-tauri/icons/icon.png (the test compares them): the menu icon must not depend on unpacking the AppImage.
write_icon() {
  base64 -d >"$1" <<'PNG'
iVBORw0KGgoAAAANSUhEUgAAAgAAAAIACAYAAAD0eNT6AAAHXUlEQVR42u3Yu3ECMQBFUeQyCMmsRDUQm5wAd6B61IEJyHFMDUrkjJA25NyBZ8zH++Gc
Apjlseze0WIBAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAPwUTACPk1ruVrhejcUzCh7kxQQAIAAAAAEAAAgAAEAAAAACAAAQAACAAAAABAAA
IAAAAAEAAAgAAEAAAAACAAAQAACAAAAABAAAIAAAQAAAAAIAABAAAIAAAAAEAAAgAAAAAQAACAAAQAAAAAIAABAAAIAAAAAEAAAgAAAAAQAACAAAQAAA
gAAAAAQAACAAAAABAABMWTABU5Za7lZgKDUWz1CcAAAAAgAAEAAAgAAAAAQAACAAAAABAAAIAABAAAAAAgAAEAAAgAAAAAQAAAgAAEAAAAACAAAQAACA
AAAABAAAIAAAAAEAAAgAAEAAAAACAAAQAACAAAAABAAAIAAAAAEAAAgAABAAAIAAAAAEAAAgAAAAAQAACAAAQAAAAAIAABAAAMAQggn4TWq5WwGmqcbi
GY8TAABAAACAAAAABAAAIAAAAAEAAAgAAEAAAAACAAAQAACAAAAABAAAIAAAAAEAAAgAAEAAAAACAAAQAACAAAAAAQAACAAAQAAAAAIAABAAAIAAAAAE
AAAgAAAAAQAACAAAQAAAAAIAABAAAIAAAAAEAAAgAAAAAQAACAAAEAAAgAAAAOYpmGBYqeU+5uvbLdej3m9/ObmJYKJqLN5BTgAAAAEAAAgAAEAAAAAC
AAAQAACAAAAABAAAIAAAQAAAAAIAABAAAIAAAAAEAAAgAAAAAQAACAAAQAAAAAIAABAAAIAAAAAEAAAgAAAAAQAACAAAQAAAgAAAAAQAACAAAAABAAAI
AABAAAAAAgAAEAAAgAAAAAQAACAAAAABAAAIAADgOmHuXzC13Md8fbvletT77S8n/xLgKdVYghMAAEAAAAACAAAQAACAAAAABAAAIAAAAAEAAAgAAEAA
AAACAAAQAACAAAAABAAAIAAAQAAAAAIAABAAAIAAAAAEAAAgAAAAAQAACAAAQAAAAAIAABAAAIAAAAAEAAAgAAAAAQAACAAAQAAAgAAAAAQAACAAAAAB
AAAIAABAAAAAAgAAEAAAgAAAAAQAACAAAAABAAAIAABAAAAAAgAAEAAAgAAAAAQAAAgAAEAAAAACAAAQAACAAAAABAAAIAAAAAEAAAgAAEAAAAACAAAQ
AACAAAAABAAAIAAAAAEAAAgAABAAAIAAAAAEAAAgAAAAAQAACAAAQAAAAAIAABAAAIAAAAAEAAAgAACAOwi3fkBquZtxvr7ePoxwg9fPdyO4/9x/PESN
JTgBAAAEAAAgAAAAAQAACAAAEAAAgAAAAAQAACAAAAABAAAIAABAAAAAAgAAEAAAgAAAAAQAACAAAAABAAAIAABAAAAAAgAAEAAAIAAAAAEAAAgAAEAA
AAACAAAQAACAAAAABAAAIAAAAAEAAAgAAEAAAAACAAAQAACAAAAABAAAIAAAQAAAAAIAABAAAIAAAAAEAAAgAAAAAQAACAAAQAAAAAIAABAAAIAAAAAE
AAAgAAAAAQAACAAAQAAAgAAAAAQAACAAAAABAAAIAABAAAAAAgAAEAAAgAAAAAQAACAAAAABAAAIAABAAAAAAgAAEAAAgAAAAAEAAAgAAEAAAAACAAAQ
AACAAAAAJiHc+gGp5W5GAPhfNZbgBAAAEAAAgAAAAAQAACAAAEAAAAACAAAQAACAAAAABAAAIAAAAAEAAAgAAEAAAAACAAAQAACAAAAABAAAIAAAAAEA
AAgAAEAAAIAAAAAEAAAgAAAAAQAACAAAQAAAAAIAABAAAIAAAAAEAAAgAAAAAQAACAAAQAAAAAIAABAAAIAAAAABAAAIAABAAAAAAgAAEAAAgAAAAAQA
ACAAAAABAAAIAABAAAAAAgAAEAAAgAAAAAQAACAAAAABAAACAAAQAACAAAAABAAAIAAAAAEAAAgAAEAAAAACAAAQAACAAAAABAAAIAAAAAEAAAgAAEAA
AAACAAAEAAAgAAAAAQAACAAAQAAAAAIAAJiEMPcvuDpuu58ZgL86bw7BCQAAIAAAAAEAAAgAAEAAAAACAAAQAACAAAAABAAAIAAAAAEAAAgAAEAAAAAC
AAAQAAAgAAAAAQAACAAAQAAAAAIAABAAAIAAAAAEAAAgAAAAAQAACAAAQAAAAAIAABAAAIAAAAAEAAAgAABAAAAAAgAAEAAAgAAAAAQAACAAAAABAACM
VDDBsFbHbbcC8IzOm4N3kBMAAEAAAAACAAAQAACAAAAABAAAIAAAAAEAAAgAABAAAIAAAAAEAAAgAAAAAQAACAAAQAAAAAIAABAAAIAAAAAEAAAgAAAA
AQAACAAAQAAAAAIAABAAACAAAAABAAAIAABAAAAAAgAAEAAAgAAAAAQAACAAAAABAAAIAABAAAAAAgAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA
AAAAAADu5Rt52jO4EgLANwAAAABJRU5ErkJggg==
PNG
}

uninstall() {
  local purge="$1"
  rm -f "$appimage" "$icon_file" "$bin" "$desktop" "$apps/blop-launcher-handler.desktop"
  rmdir "$opt" 2>/dev/null || true
  find "$icons" -path '*/apps/blop-launcher.png' -delete 2>/dev/null || true
  refresh_menus
  say "Blop Launcher odinstalowany."
  local data="$data_home/blop-launcher"
  if [[ "$purge" != 1 ]]; then
    [[ -d "$data" ]] && say "Dane gry zostały w $data (usuń je: --uninstall --purge)."
    return
  fi
  local moved=""
  [[ -f "$data/data-location.json" ]] &&
    moved=$(sed -n 's/.*"dataDir"[[:space:]]*:[[:space:]]*"\([^"]*\)".*/\1/p' "$data/data-location.json")
  echo "Zostaną usunięte WSZYSTKIE dane launchera: światy, zrzuty ekranu, ustawienia, zalogowane konta:"
  echo "  $data"
  [[ -n "$moved" ]] && echo "  $moved (folder danych przeniesiony w ustawieniach)"
  echo "  $data_home/$id"
  local answer=""
  read -r -p 'Wpisz "usuń", aby potwierdzić: ' answer </dev/tty || true
  [[ "$answer" == "usuń" ]] || { say "Dane zostają."; return; }
  rm -rf "${data:?}" "${data_home:?}/$id" "${XDG_CACHE_HOME:-$HOME/.cache}/$id"
  [[ -n "$moved" && "$moved" == /* && "$moved" != "$HOME" ]] && rm -rf "$moved"
  say "Dane usunięte."
}

# The AppImage asset of the latest release and its sha256, from the GitHub API (no jq: one field per line).
latest_asset() {
  curl -fsSL -H 'Accept: application/vnd.github+json' "https://api.github.com/repos/$repo/releases/latest" |
    awk -F'"' '
      /"digest":/ { digest = $4 }
      /"browser_download_url":/ && $4 ~ /_amd64\.AppImage$/ && !found { print $4 " " digest; found = 1 }'
}

install() {
  [[ "$(uname -s)" == Linux ]] || die "Ten skrypt jest dla Linuksa (Windows: instalator .exe z wydania)."
  [[ "$(uname -m)" == x86_64 ]] || die "Blop Launcher wydawany jest tylko dla x86_64 (ten komputer: $(uname -m))."
  tmp="$(mktemp -d)"
  trap 'rm -rf "$tmp"' EXIT
  local new="$tmp/blop-launcher.AppImage"

  if [[ -n "${BLOP_APPIMAGE:-}" ]]; then
    cp "$BLOP_APPIMAGE" "$new"
  else
    command -v curl >/dev/null || die "Brak programu curl — zainstaluj go menedżerem pakietów."
    local url digest
    read -r url digest < <(latest_asset) || true
    [[ -n "${url:-}" ]] || die "Nie znalazłem AppImage w najnowszym wydaniu $repo (brak sieci albo limit API GitHuba — spróbuj za chwilę)."
    say "Pobieram ${url##*/}…"
    curl -fL --progress-bar -o "$new" "$url"
    if [[ "${digest:-}" == sha256:* ]]; then
      echo "${digest#sha256:}  $new" | sha256sum -c --quiet - >/dev/null 2>&1 ||
        die "Suma kontrolna pobranego pliku się nie zgadza — przerwano (spróbuj ponownie)."
    fi
  fi
  chmod 755 "$new"

  # Theme icons in small sizes from inside the AppImage (its runtime unpacks files without FUSE).
  (cd "$tmp" && "$new" --appimage-extract 'usr/share/icons/*' >/dev/null 2>&1) || true
  local icon size
  for icon in "$tmp"/squashfs-root/usr/share/icons/hicolor/*/apps/blop-launcher.png; do
    [[ -f "$icon" ]] || continue
    size="$(basename "$(dirname "$(dirname "$icon")")")"
    [[ "$size" =~ ^[0-9]+x[0-9]+$ ]] || continue
    mkdir -p "$icons/$size/apps"
    cp "$icon" "$icons/$size/apps/blop-launcher.png"
  done

  # Replace with a rename: a running launcher keeps its old file until it closes.
  mkdir -p "$opt" "$(dirname "$bin")" "$apps"
  local fresh=1
  [[ -f "$appimage" ]] && fresh=0
  mv -f "$new" "$appimage"
  write_icon "$icon_file"
  mkdir -p "$icons/512x512/apps"
  cp "$icon_file" "$icons/512x512/apps/blop-launcher.png"
  ln -sfn "$appimage" "$bin"

  # The static AppImage runtime mounts itself with fusermount; without FUSE it can unpack on every start instead.
  local exec_line="\"$appimage\" %U"
  if ! command -v fusermount3 >/dev/null && ! command -v fusermount >/dev/null; then
    warn "Brak FUSE (fusermount): launcher będzie się rozpakowywał przy każdym starcie (wolniej)."
    warn "Lepiej doinstalować pakiet fuse3 (np. sudo apt install fuse3 / sudo dnf install fuse3 / sudo pacman -S fuse3)."
    exec_line="env APPIMAGE_EXTRACT_AND_RUN=1 \"$appimage\" %U"
  fi
  # Icon = a file, not a theme name: a running desktop (KDE Plasma) may not notice new icons in the theme.
  cat >"$desktop" <<EOF
[Desktop Entry]
Type=Application
Name=Blop Launcher
Comment=Minecraft z paczkami znajomych
Comment[en]=Minecraft launcher for friends
Exec=$exec_line
TryExec=$appimage
Icon=$icon_file
Terminal=false
Categories=Game;
Keywords=minecraft;mc;launcher;blop;
StartupWMClass=blop-launcher
MimeType=x-scheme-handler/blop;
EOF
  refresh_menus

  if [[ $fresh == 1 ]]; then
    say "Zainstalowano Blop Launcher: znajdziesz go w menu aplikacji (Gry)."
  else
    say "Zaktualizowano Blop Launcher (jeśli był uruchomiony, nowa wersja ruszy po ponownym otwarciu)."
  fi
  say "Launcher aktualizuje się sam. Odinstalowanie: ten sam skrypt z --uninstall."
  case ":$PATH:" in
    *":$HOME/.local/bin:"*) ;;
    *) say "Polecenie blop-launcher zadziała w terminalu po dodaniu ~/.local/bin do PATH." ;;
  esac
}

[[ "$(id -u)" != 0 ]] || die "Uruchom bez sudo — launcher instaluje się dla Twojego użytkownika."
case "${1:-}" in
  "") install ;;
  --uninstall) [[ "${2:-}" == "" || "${2:-}" == --purge ]] || die "nieznana opcja: $2"
               uninstall "$([[ "${2:-}" == --purge ]] && echo 1 || echo 0)" ;;
  -h|--help) sed -n '2,13p' "$0" 2>/dev/null || true ;;
  *) die "nieznana opcja: $1 (bez opcji = instalacja, --uninstall [--purge] = usunięcie)" ;;
esac
