#!/bin/sh
# Bikin dist/Coretan.app (macOS).
set -e
cd "$(dirname "$0")"
cargo build --release
APP=dist/Coretan.app
SET=target/coretan.iconset
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources" "$SET"
cp target/release/coretan "$APP/Contents/MacOS/coretan"
for n in 16 32 128 256 512; do
  target/release/coretan --write-icon $n "$SET/icon_${n}x${n}.png"
  target/release/coretan --write-icon $((n * 2)) "$SET/icon_${n}x${n}@2x.png"
done
iconutil -c icns "$SET" -o "$APP/Contents/Resources/coretan.icns"
cat > "$APP/Contents/Info.plist" <<P
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleName</key><string>Coretan</string>
<key>CFBundleIdentifier</key><string>app.coretan.desktop</string>
<key>CFBundleExecutable</key><string>coretan</string>
<key>CFBundleIconFile</key><string>coretan</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>0.1.0</string>
<key>NSHumanReadableCopyright</key><string>MIT License</string>
<key>NSHighResolutionCapable</key><true/>
</dict></plist>
P
codesign --force --sign - "$APP"
# Tanpa tanggal baru, Finder terus menampilkan ikon lama dari cache-nya.
touch "$APP"
echo "Jadi: $APP"
