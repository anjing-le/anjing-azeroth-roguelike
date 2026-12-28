#!/usr/bin/env bash
# Requires JDK 17, Gradle 8.11.1+ (8.x), cargo-ndk 4, SDK 35 + NDK r28.
# For your own key set AZS_KEYSTORE, AZS_STORE_PASS, AZS_KEY_ALIAS and
# optionally AZS_KEY_PASS. Otherwise a local PKCS12 identity is reused.
set -euo pipefail
cd "$(dirname "$0")/.."
root=$PWD
manifest=crates/warcraft-survivors-mobile/Cargo.toml
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$root/target/android}"
# Keep ELF load segments compatible with 16 KiB Android devices.
export CARGO_TARGET_AARCH64_LINUX_ANDROID_RUSTFLAGS="${CARGO_TARGET_AARCH64_LINUX_ANDROID_RUSTFLAGS:-} -C link-arg=-Wl,-z,max-page-size=16384"
version=$(awk -F '"' '/^version = "/ { print $2; exit }' Cargo.toml)
[[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || exit 1
export AZS_VERSION="$version"
export AZS_COMMIT="$(git rev-parse --short HEAD 2>/dev/null || true)"
export ANDROID_HOME="${ANDROID_HOME:-${ANDROID_SDK_ROOT:-$HOME/Library/Android/sdk}}"
if [[ -n "${JAVA_HOME:-}" ]]; then export PATH="$JAVA_HOME/bin:$PATH"; fi
command -v cargo-ndk >/dev/null || { echo "Install cargo-ndk: cargo install cargo-ndk --locked" >&2; exit 1; }
ndk=(cargo ndk --manifest-path "$manifest" -t arm64-v8a -P 26)
case "${1:-}" in
    --check) exec "${ndk[@]}" check --lib --locked ;;
    "") ;;
    *) echo "Usage: $0 [--check]" >&2; exit 2 ;;
esac
tools="$ANDROID_HOME/build-tools/35.0.0"
[[ -x "$tools/apksigner" ]] || { echo 'Install build-tools;35.0.0 and platforms;android-35 with sdkmanager.' >&2; exit 1; }
gradle="${GRADLE:-gradle}"
command -v "$gradle" >/dev/null || { echo "Set GRADLE to a Gradle 8.14.2 executable." >&2; exit 1; }
work="$root/target/mobile/android"
mkdir -p "$work"
stage=$(mktemp -d "$work/stage.XXXXXXXX")
trap 'rm -rf "$stage"' EXIT
# Package the same C++ runtime used when linking GameActivity.
"${ndk[@]}" --link-libcxx-shared -o "$stage/libs" build --lib --locked --release
for so in libwarcraft_survivors_mobile.so libc++_shared.so; do
    test -s "$stage/libs/arm64-v8a/$so"
done
"$gradle" --no-daemon -p mobile/android :app:assembleRelease \
    "-PnativeLibs=$stage/libs" "-PversionName=$version" "-PversionCode=${AZS_BUILD_NUMBER:-1}"
apk=mobile/android/app/build/outputs/apk/release/app-release-unsigned.apk
"$tools/zipalign" -c -P 16 4 "$apk"

umask 077
if [[ -z "${AZS_KEYSTORE:-}" ]]; then
    keys="${AZS_KEY_DIR:-${XDG_CONFIG_HOME:-$HOME/.config}/anjing/azeroth-survivors}"
    mkdir -p "$keys"
    AZS_KEYSTORE="$keys/release.p12"
    AZS_KEY_ALIAS=survivors
    if [[ ! -e "$AZS_KEYSTORE" && ! -e "$keys/pass" ]]; then
        (set -C; openssl rand -hex 32 > "$keys/pass")
        keytool -genkeypair -noprompt -storetype PKCS12 -keystore "$AZS_KEYSTORE" \
            -storepass:file "$keys/pass" -alias "$AZS_KEY_ALIAS" -keyalg RSA -keysize 3072 \
            -dname "CN=Azeroth Survivors Local" -validity 36500
    fi
    [[ -s "$AZS_KEYSTORE" && -s "$keys/pass" ]] || { echo "Incomplete key pair in $keys. Restore from backup." >&2; exit 1; }
    echo "Back up the private signing directory for future updates: $keys"
    pass=(--ks-pass "file:$keys/pass")
else
    : "${AZS_STORE_PASS:?Set AZS_STORE_PASS}" "${AZS_KEY_ALIAS:?Set AZS_KEY_ALIAS}"
    pass=(--ks-pass env:AZS_STORE_PASS)
    if [[ -n "${AZS_KEY_PASS:-}" ]]; then pass+=(--key-pass env:AZS_KEY_PASS); fi
fi
"$tools/apksigner" sign --ks "$AZS_KEYSTORE" --ks-key-alias "$AZS_KEY_ALIAS" \
    "${pass[@]}" --out "$stage/game.apk" "$apk"
"$tools/apksigner" verify --verbose "$stage/game.apk"
python3 - "$stage/game.apk" <<'PY'
import sys, zipfile
with zipfile.ZipFile(sys.argv[1]) as package:
    entries = set(package.namelist())
    for path in entries:
        if path.lower().endswith(".mpq"):
            raise SystemExit("Unexpected MPQ: " + path)
    for lib in ("libwarcraft_survivors_mobile.so", "libc++_shared.so"):
        if "lib/arm64-v8a/" + lib not in entries:
            raise SystemExit("Missing " + lib)
PY
out="$root/target/mobile/Azeroth-Survivors-$version-android-arm64.apk"
mv -f "$stage/game.apk" "$out"
echo "$out"
