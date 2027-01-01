#!/usr/bin/env bash
# Builds the version in Cargo.toml and publishes it on GitHub: the APK and the desktop programs.
# It runs on your PC, so the Android key never leaves it. It needs what README.md lists under Android, and gh.
#   deploy/release.sh --build    only build and check, into target/release-files
#   deploy/release.sh            the same, then publish
set -euo pipefail
cd "$(dirname "$0")/.."

die() { echo "$1" >&2; exit 1; }
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml)
out=$PWD/target/release-files
name=KW-$version-linux-x86_64

grep -q "\"version\": \"$version\"" app/src-tauri/tauri.conf.json || die "tauri.conf.json has another version than Cargo.toml."
# With the debug key, the phone would refuse every later update.
[[ -f app/src-tauri/gen/android/keystore.properties ]] || die "keystore.properties is missing, so the APK would get the wrong key."
: "${JAVA_HOME:?}" "${ANDROID_HOME:?}" "${NDK_HOME:?}"
if [[ ${1:-} != --build ]]; then
  [[ -z $(git status --porcelain) ]] || die "Commit your changes first."
  git fetch -q origin main
  [[ $(git rev-parse HEAD) == $(git rev-parse origin/main) ]] || die "Push main first."
  ! gh release view "v$version" >/dev/null 2>&1 || die "v$version is published already. Raise the version in Cargo.toml and tauri.conf.json."
fi

(cd app && pnpm install --frozen-lockfile && pnpm check && pnpm test)
cargo test --locked
(cd app && pnpm tauri android build --apk --split-per-abi --target aarch64)
cargo build --release --locked --target-dir target -p kw-cli
cargo build --release --locked --target-dir target -p kw-app --features tauri/custom-protocol

rm -rf "$out" && mkdir -p "$out/$name/target/release"
cp app/src-tauri/gen/android/app/build/outputs/apk/arm64/release/app-arm64-release.apk "$out/KW-$version.apk"
cp target/release/{kw,kw-app} "$out/$name/target/release/"
cp -r --parents applet app/design/icon.svg deploy/{install.sh,kw-app.desktop,kw-sync.service} "$out/$name/"

# The files are public, so they must not hold the folders of this PC.
mkdir "$out/apk" && unzip -q "$out/KW-$version.apk" -d "$out/apk"
! grep -rlaF "$HOME" "$out/apk" "$out/$name" || die "These files contain $HOME. Nothing was published."

tar -C "$out" --owner=0 --group=0 -czf "$out/$name.tar.gz" "$name"
rm -rf "$out/apk" "${out:?}/$name"
ls -lh "$out"
[[ ${1:-} != --build ]] || exit 0

gh release create "v$version" --target "$(git rev-parse HEAD)" --title "KW $version" --generate-notes \
  --notes "**Android**: install \`KW-$version.apk\` over the old one. Your notes stay.

**Desktop** (x86-64, Arch or CachyOS with Plasma 6 and \`webkit2gtk-4.1\`): unpack \`$name.tar.gz\` and run \`deploy/install.sh\`.

Update both on the same day: two versions with a different sync format do not sync." \
  "$out/KW-$version.apk" "$out/$name.tar.gz"
