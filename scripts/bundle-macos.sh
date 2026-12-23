#!/usr/bin/env bash
# Build the native Blood application, then ad-hoc sign the finished bundle.
set -euo pipefail
cd "$(dirname "$0")/.."
profile="${PROFILE:-release}"
case "$profile" in
    release) flags=(--release --opt z --lto full) ;;
    debug) flags=(--dev) ;;
    *) echo 'Set PROFILE to release or debug' >&2; exit 2 ;;
esac
mkdir -p "target/$profile" target/bundle
exe="target/$profile/haven"
scripts/blood.sh build haven.main "${flags[@]}" -o "$exe" "$@"
stage="$(mktemp -d target/bundle/.stage.XXXXXXXX)"
trap 'rm -rf "$stage"' EXIT
app="$stage/Haven.app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp -X "$exe" "$app/Contents/MacOS/haven"
cp -X assets/Info.plist.template "$app/Contents/Info.plist"
cp -X assets/AppIcon.icns "$app/Contents/Resources/AppIcon.icns"
if [[ "$profile" == release ]]; then /usr/bin/strip "$app/Contents/MacOS/haven"; fi
codesign --force --sign - "$app"
codesign --verify --strict --deep "$app"
if [[ -e target/bundle/Haven.app ]]; then mv target/bundle/Haven.app "$stage/previous"; fi
mv "$app" target/bundle/Haven.app
echo "Built $PWD/target/bundle/Haven.app"
