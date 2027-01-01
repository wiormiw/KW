#!/usr/bin/env bash
# Builds KW for the iPhone. It only runs on a Mac with Xcode, Homebrew, rustup, Node and pnpm.
#   deploy/ios.sh            build and start it on the iPhone at the cable
#   deploy/ios.sh --store    build the .ipa for TestFlight, to upload with Apple's Transporter app
# With more than one Apple team in Xcode, set APPLE_DEVELOPMENT_TEAM to the id of yours.
set -euo pipefail
cd "$(dirname "$0")/../app"

die() { echo "$1" >&2; exit 1; }
[[ ${1:-} == "" || $1 == --store ]] || die "Unknown option: $1"
[[ $(uname) == Darwin ]] || die "Apple only lets a Mac build iPhone apps."
xcodebuild -version >/dev/null 2>&1 || die "Install Xcode from the App Store, open it once, then run: sudo xcode-select -s /Applications/Xcode.app"
for tool in brew rustup node pnpm; do command -v "$tool" >/dev/null || die "$tool is missing. README.md says what an iPhone build needs."; done

rustup target add aarch64-apple-ios aarch64-apple-ios-sim
pnpm install --frozen-lockfile
[[ -d src-tauri/gen/apple ]] || pnpm tauri ios init --ci

# The new project has the icon of Tauri. Into a temporary folder, so the icons in git stay as they are.
icons=$(mktemp -d)
trap 'rm -rf "$icons"' EXIT
pnpm tauri icon design/icon.json -o "$icons"
cp "$icons"/ios/*.png src-tauri/gen/apple/Assets.xcassets/AppIcon.appiconset/

if [[ ${1:-} == --store ]]; then
  # App Store Connect refuses a build number that it has seen before.
  pnpm tauri ios build --export-method app-store-connect --config "{\"bundle\":{\"iOS\":{\"bundleVersion\":\"$(date -u +%y%m%d%H%M)\"}}}"
  echo "Upload this with Transporter: $(ls "$PWD"/src-tauri/gen/apple/build/arm64/*.ipa)"
else
  pnpm tauri ios run --release
fi
