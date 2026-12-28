#!/usr/bin/env bash
# The player build has no source-tree install path. Stage only the executable
# and metadata, never copy a client, a config folder or an existing app tree.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"
APP_NAME="Azeroth Survivors.app"
APP="$ROOT/$APP_NAME"
BIN=warcraft-survivors
VERSION=$(awk -F '"' '/^version = "/ { print $2; exit }' Cargo.toml)
[[ "$VERSION" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || { echo "Invalid workspace version." >&2; exit 1; }
case "${1:-}" in
    ""|--zip) ;;
    *) echo "Usage: $0 [--zip]" >&2; exit 2 ;;
esac

cargo build --locked --release --no-default-features -p "$BIN" --target-dir "$ROOT/target"
stage=$(mktemp -d "$ROOT/target/survivors-bundle.XXXXXXXX")
trap 'rm -rf "$stage"' EXIT
bundle="$stage/$APP_NAME"
mkdir -p "$bundle/Contents/MacOS" "$bundle/Contents/Resources"
install -m 755 "$ROOT/target/release/$BIN" "$bundle/Contents/MacOS/$BIN"
install -m 644 "$ROOT/assets/icon/AppIcon.icns" "$bundle/Contents/Resources/AppIcon.icns"

cat > "$bundle/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
    <key>CFBundleName</key><string>Azeroth Survivors</string>
    <key>CFBundleDisplayName</key><string>艾泽拉斯肉鸽 (Anjing Edition)</string>
    <key>CFBundleIdentifier</key><string>com.anjing.azeroth.roguelike</string>
    <key>CFBundleVersion</key><string>$VERSION</string>
    <key>CFBundleShortVersionString</key><string>$VERSION</string>
    <key>CFBundleExecutable</key><string>$BIN</string>
    <key>CFBundleIconFile</key><string>AppIcon</string>
    <key>CFBundlePackageType</key><string>APPL</string>
    <key>NSHighResolutionCapable</key><true/>
</dict></plist>
PLIST
plutil -lint "$bundle/Contents/Info.plist"
codesign --force --sign - --timestamp=none "$bundle"
codesign --verify --strict "$bundle"

# Reject extra files or symbolic links. Build a ZIP only from the fresh stage.
while IFS= read -r -d '' entry; do
    case "$entry" in
        "$bundle/Contents/Info.plist"|"$bundle/Contents/MacOS/$BIN"|"$bundle/Contents/Resources/AppIcon.icns"|"$bundle/Contents/_CodeSignature/CodeResources")
            [[ -f "$entry" && ! -L "$entry" ]] || exit 1 ;;
        *) echo "Unexpected file in app: $entry" >&2; exit 1 ;;
    esac
done < <(find "$bundle" ! -type d -print0)

if [[ "${1:-}" == "--zip" ]]; then
    archive="Azeroth-Survivors-$VERSION-macOS-$(uname -m).zip"
    mkdir -p "$ROOT/target/releases"
    ditto -c -k --norsrc --keepParent "$bundle" "$stage/$archive"
    (cd "$stage" && shasum -a 256 "$archive" > "$archive.sha256")
    mv "$stage/$archive" "$stage/$archive.sha256" "$ROOT/target/releases/"
    echo "Local release: target/releases/$archive"
fi

# Retain a previous local build for recovery. Never merge it into the new one.
if [[ -e "$APP" || -L "$APP" ]]; then
    previous=$(mktemp -d "$ROOT/target/previous-app.XXXXXXXX")
    mv "$APP" "$previous/"
    echo "Previous app saved in $previous"
fi
mv "$bundle" "$APP"
echo "App ready: $APP"
