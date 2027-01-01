#!/usr/bin/env bash
# Installs KW for this user only: the app, the kw command, the applet and the sync service. No root.
# It builds KW first, except in a downloaded release, which has the programs already.
#   deploy/install.sh            install or update
#   deploy/install.sh --remove   remove the programs. The notes in ~/.local/share/kw stay.
set -euo pipefail
cd "$(dirname "$0")/.."

id=dev.wiormiw.kw
bin=$HOME/.local/bin
data=${XDG_DATA_HOME:-$HOME/.local/share}
units=${XDG_CONFIG_HOME:-$HOME/.config}/systemd/user

if [[ ${1:-} == --remove ]]; then
  systemctl --user disable --now kw-sync.service 2>/dev/null || true
  kpackagetool6 -t Plasma/Applet -r "$id" || true
  rm -f "$bin/kw" "$bin/kw-app" "$units/kw-sync.service" "$data/applications/kw-app.desktop" "$data/icons/hicolor/scalable/apps/$id.svg"
  systemctl --user daemon-reload
  echo "KW is removed. Your notes are still in $data/kw"
  exit
fi

# An old icon cache hides new icons, and the running Plasma must hear that they changed.
refresh_icons() {
  local icons=$data/icons/hicolor
  [[ ! -f $icons/icon-theme.cache ]] || gtk-update-icon-cache -qft "$icons" || rm -f "$icons/icon-theme.cache"
  for group in 0 1 2 3 4 5; do
    dbus-send --session --type=signal /KIconLoader org.kde.KIconLoader.iconChanged int32:$group || true
  done
  kbuildsycoca6 2>/dev/null || true
}

[[ -f Cargo.toml ]] && build=1 || build=
for tool in ${build:+cargo pnpm} kpackagetool6; do
  command -v "$tool" >/dev/null || { echo "$tool is missing. See README.md." >&2; exit 1; }
done

if [[ $build ]]; then
  (cd app && pnpm install --frozen-lockfile && pnpm build)
  cargo build --release --locked -p kw-cli
  cargo build --release --locked -p kw-app --features tauri/custom-protocol
fi

mkdir -p "$data/kw" && chmod 700 "$data/kw"
# install replaces the file, so a KW that is open keeps running its old version.
install -Dm755 target/release/kw "$bin/kw"
install -Dm755 target/release/kw-app "$bin/kw-app"
install -Dm644 app/design/icon.svg "$data/icons/hicolor/scalable/apps/$id.svg"
install -Dm644 deploy/kw-app.desktop "$data/applications/kw-app.desktop"
sed -i "s#^Exec=kw-app#Exec=$bin/kw-app#" "$data/applications/kw-app.desktop"
install -Dm644 deploy/kw-sync.service "$units/kw-sync.service"
sed -i "s#%h/.local/share/kw#$data/kw#" "$units/kw-sync.service"

kpackagetool6 -t Plasma/Applet -u applet 2>/dev/null || kpackagetool6 -t Plasma/Applet -i applet
systemctl --user daemon-reload
systemctl --user enable kw-sync.service
systemctl --user restart kw-sync.service
refresh_icons

echo "KW is installed. Start it from the menu, and add the applet with a right click on the panel."
