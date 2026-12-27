#!/usr/bin/env bash
# 构建 Apple Silicon / macOS 原生客户端并生成双击即玩的 Azeroth Survivors.app
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
APP_BUNDLE="$ROOT/Azeroth Survivors.app"

cd "$ROOT"
echo "正在编译 release 原生客户端 (warcraft-survivors)..."
cargo build --release -p warcraft-survivors

mkdir -p "$APP_BUNDLE/Contents/MacOS"

cat > "$APP_BUNDLE/Contents/Info.plist" <<'PLIST'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleName</key>
    <string>Azeroth Survivors</string>
    <key>CFBundleDisplayName</key>
    <string>艾泽拉斯肉鸽 (Anjing Edition)</string>
    <key>CFBundleIdentifier</key>
    <string>com.anjing.azeroth.roguelike</string>
    <key>CFBundleVersion</key>
    <string>0.2.0</string>
    <key>CFBundleShortVersionString</key>
    <string>0.2.0</string>
    <key>CFBundleExecutable</key>
    <string>launch</string>
    <key>CFBundlePackageType</key>
    <string>APPL</string>
    <key>NSHighResolutionCapable</key>
    <true/>
</dict>
</plist>
PLIST

cat > "$APP_BUNDLE/Contents/MacOS/launch" <<'LAUNCH'
#!/usr/bin/env bash
set -euo pipefail

APP_DIR="$(cd "$(dirname "$0")/../../.." && pwd)"
BIN="$APP_DIR/target/release/warcraft-survivors"
DATA="${WOW_DATA:-$APP_DIR/wow-data/Data}"

if [ ! -x "$BIN" ]; then
  osascript -e 'display alert "未找到已编译客户端" message "请先在项目目录执行 make macos-app 或 cargo build --release -p warcraft-survivors" as critical'
  exit 1
fi

if [ ! -f "$DATA/terrain.MPQ" ]; then
  osascript -e 'display alert "未找到 WoW 1.12.1 游戏素材" message "请先执行 make fetch-data 或设置 WOW_DATA 指向本地 Data 目录" as critical'
  exit 1
fi

cd "$APP_DIR"
export WOW_DATA="$DATA"
exec "$BIN" >> /tmp/anjing-azeroth-roguelike.log 2>&1
LAUNCH

chmod +x "$APP_BUNDLE/Contents/MacOS/launch"
echo "完成！可双击打开：$APP_BUNDLE"
