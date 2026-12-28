#!/usr/bin/env bash
# Default: unsigned device IPA for re-signing in AltStore, SideStore or Sideloadly.
# With local Xcode signing assets: IOS_TEAM_ID=... [IOS_BUNDLE_ID=...] scripts/build-ios.sh
# Check only: scripts/build-ios.sh --check
set -euo pipefail
cd "$(dirname "$0")/.."
root=$PWD
manifest=crates/warcraft-survivors-mobile/Cargo.toml
target=aarch64-apple-ios
version=$(awk -F '"' '/^version = "/ { print $2; exit }' Cargo.toml)
[[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || exit 1
export AZS_VERSION="$version"
export AZS_COMMIT="$(git rev-parse --short HEAD 2>/dev/null || true)"
export IPHONEOS_DEPLOYMENT_TARGET=15.0
sdk="$(xcrun --sdk iphoneos --show-sdk-path)"
[[ -d "$sdk" ]] || { echo "Install the Xcode iOS platform." >&2; exit 1; }
# Honor a pre-included header when building from an external Xcode workspace.
# cc normally splits flags on spaces. Preserve quoted project paths.
if [[ "${CFLAGS_aarch64_apple_ios:-}" != *"/lua-ios.h"* ]]; then
    export CC_SHELL_ESCAPED_FLAGS=1
    export CFLAGS_aarch64_apple_ios="${CFLAGS_aarch64_apple_ios:-} -include \"$root/mobile/ios/lua-ios.h\""
fi
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$root/target}"
args=(--manifest-path "$manifest" --locked --lib --target "$target")
case "${1:-}" in
    --check) exec cargo check "${args[@]}" ;;
    "") ;;
    *) echo "Usage: $0 [--check]" >&2; exit 2 ;;
esac
command -v xcodegen >/dev/null || { echo "Install XcodeGen: brew install xcodegen" >&2; exit 1; }
work="$root/target/mobile/ios"
mkdir -p "$work" "$root/target/mobile"
# Ask rustc for this build's exact Apple frameworks and system libraries.
CARGO_TERM_COLOR=never cargo rustc "${args[@]}" --release --crate-type staticlib \
    --message-format=json-render-diagnostics -- --print native-static-libs \
    2>&1 > "$work/artifacts.jsonl" | tee "$work/rust.log"
native=$(sed -n 's/^.*native-static-libs: //p' "$work/rust.log" | tail -1)
archive="$(cd "$CARGO_TARGET_DIR" && pwd)/$target/release/libwarcraft_survivors_mobile.a"
[[ -n "$native" && -s "$archive" ]] || { echo "Missing Rust library or native linker flags." >&2; exit 1; }
# mlua-sys requests static:-bundle=lua5.1. Its archive is deliberately
# outside the Rust staticlib. Only use the path Cargo resolved for this build.
lua_dir=$(python3 - "$work/artifacts.jsonl" <<'PYTHON'
import json, pathlib, sys
with open(sys.argv[1]) as messages:
    for message in map(json.loads, messages):
        if "static:-bundle=lua5.1" in message.get("linked_libs", []):
            for directory in message["linked_paths"]:
                path = pathlib.Path(directory.partition("=")[2])
                if (path / "liblua5.1.a").is_file():
                    print(path)
                    sys.exit()
raise SystemExit("Missing target Lua 5.1 archive")
PYTHON
)
# Whitelist project inputs. Rebuilding after a signed build must never carry
# an old provisioning profile into an unsigned app.
stage=$(mktemp -d "$work/stage.XXXXXXXX")
trap 'rm -rf "$stage"' EXIT
cp -R mobile/ios/{main.m,Info.plist,project.yml,Assets.xcassets} "$stage/"
(cd "$stage" && xcodegen generate)
signing=(CODE_SIGNING_ALLOWED=NO CODE_SIGNING_REQUIRED=NO)
signing_flags=()
if [[ -n "${IOS_TEAM_ID:-}" ]]; then
    signing=(DEVELOPMENT_TEAM="$IOS_TEAM_ID" CODE_SIGN_STYLE=Automatic CODE_SIGN_IDENTITY="Apple Development")
    signing_flags=(-allowProvisioningUpdates)
fi
xcodebuild -project "$stage/AzerothSurvivors.xcodeproj" -scheme AzerothSurvivors \
    -configuration Release -sdk iphoneos -destination 'generic/platform=iOS' \
    -derivedDataPath "$stage/DerivedData" "${signing_flags[@]}" ARCHS=arm64 ONLY_ACTIVE_ARCH=NO \
    "LIBRARY_SEARCH_PATHS=\"$lua_dir\"" "AZS_STATIC_LIB=$archive" "AZS_NATIVE_LIBS=$native" "MARKETING_VERSION=$version" \
    "CURRENT_PROJECT_VERSION=${AZS_BUILD_NUMBER:-1}" \
    "PRODUCT_BUNDLE_IDENTIFIER=${IOS_BUNDLE_ID:-com.anjing.azeroth.roguelike}" \
    "${signing[@]}" build
app="$stage/DerivedData/Build/Products/Release-iphoneos/AzerothSurvivors.app"
xcrun lipo "$app/AzerothSurvivors" -verify_arch arm64
if [[ -n "${IOS_TEAM_ID:-}" ]]; then
    codesign --verify --strict "$app"
    test -s "$app/embedded.mobileprovision"
fi
mkdir "$stage/Payload"
ditto "$app" "$stage/Payload/AzerothSurvivors.app"
(cd "$stage" && /usr/bin/zip -qry game.ipa Payload)
python3 - "$stage/game.ipa" <<'PY'
import plistlib, sys, zipfile
with zipfile.ZipFile(sys.argv[1]) as package:
    for name in package.namelist():
        if not name.startswith("Payload/") or name.lower().endswith(".mpq"):
            raise SystemExit("Unexpected IPA entry: " + name)
    info = plistlib.loads(package.read("Payload/AzerothSurvivors.app/Info.plist"))
    if not (info.get("UIFileSharingEnabled") and info.get("LSSupportsOpeningDocumentsInPlace")):
        raise SystemExit("Files access disabled")
PY
out="$root/target/mobile/Azeroth-Survivors-$version-ios-arm64.ipa"
mv -f "$stage/game.ipa" "$out"
echo "$out"
if [[ -z "${IOS_TEAM_ID:-}" ]]; then
    echo "Unsigned device IPA. Re-sign with AltStore / SideStore / Sideloadly before installing."
fi
