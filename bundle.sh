#!/bin/sh
# Bikin dist/Coretan.app (macOS).
# Dengan --dmg: isinya untuk Apple Silicon dan Intel sekaligus, lalu dibungkus jadi dist/Coretan-mac.dmg.
set -e
cd "$(dirname "$0")"
VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n 1)
export MACOSX_DEPLOYMENT_TARGET=11.0
BIN=target/release/coretan
if [ "$1" = --dmg ]; then
  cargo build --release --locked --target aarch64-apple-darwin --target x86_64-apple-darwin
  mkdir -p target/release
  lipo -create target/aarch64-apple-darwin/release/coretan target/x86_64-apple-darwin/release/coretan \
    -output target/coretan-universal
  BIN=target/coretan-universal
else
  cargo build --release
fi
APP=dist/Coretan.app
SET=target/coretan.iconset
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources" "$SET"
cp "$BIN" "$APP/Contents/MacOS/coretan"
for n in 16 32 128 256 512; do
  "$BIN" --write-icon $n "$SET/icon_${n}x${n}.png"
  "$BIN" --write-icon $((n * 2)) "$SET/icon_${n}x${n}@2x.png"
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
<key>CFBundleShortVersionString</key><string>$VERSION</string>
<key>CFBundleVersion</key><string>$VERSION</string>
<key>LSMinimumSystemVersion</key><string>11.0</string>
<key>CFBundleDocumentTypes</key><array>
<dict>
<key>CFBundleTypeName</key><string>Coretan diagram</string>
<key>CFBundleTypeRole</key><string>Editor</string>
<key>LSHandlerRank</key><string>Owner</string>
<key>CFBundleTypeIconFile</key><string>coretan</string>
<key>LSItemContentTypes</key><array><string>app.coretan.diagram</string></array>
</dict>
<dict>
<key>CFBundleTypeName</key><string>Diagram</string>
<key>CFBundleTypeRole</key><string>Viewer</string>
<key>LSHandlerRank</key><string>Alternate</string>
<key>CFBundleTypeExtensions</key><array>
<string>drawio</string><string>excalidraw</string><string>mmd</string><string>mermaid</string>
</array>
</dict>
</array>
<key>UTExportedTypeDeclarations</key><array><dict>
<key>UTTypeIdentifier</key><string>app.coretan.diagram</string>
<key>UTTypeDescription</key><string>Coretan diagram</string>
<key>UTTypeIconFile</key><string>coretan</string>
<key>UTTypeConformsTo</key><array><string>public.data</string><string>public.content</string></array>
<key>UTTypeTagSpecification</key><dict>
<key>public.filename-extension</key><array><string>coretan</string></array>
</dict>
</dict></array>
<key>NSHumanReadableCopyright</key><string>MIT License</string>
<key>NSHighResolutionCapable</key><true/>
</dict></plist>
P
cp LICENSE THIRD_PARTY.md "$APP/Contents/Resources/"
codesign --force --sign - "$APP"
# Tanpa tanggal baru, Finder terus menampilkan ikon lama dari cache-nya.
touch "$APP"
echo "Jadi: $APP"

if [ "$1" = --dmg ]; then
  ROOT=target/dmg
  rm -rf "$ROOT"
  mkdir -p "$ROOT"
  cp -R "$APP" "$ROOT/"
  ln -s /Applications "$ROOT/Applications"
  hdiutil create -quiet -volname Coretan -srcfolder "$ROOT" -fs HFS+ -format UDZO -ov dist/Coretan-mac.dmg
  echo "Jadi: dist/Coretan-mac.dmg"
fi
