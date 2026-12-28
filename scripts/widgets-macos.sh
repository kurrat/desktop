#!/usr/bin/env bash
# Builds the desktop widgets (macos/Widgets) into a Nimbra.app: the program macOS starts to
# draw them, and the small library the app has them drawn again with. For both kinds of Mac.
# Called by bundle-macos.sh; signed with the app, by sign-macos.sh.
set -euo pipefail
cd "$(dirname "$0")/.."
APP="$1"
VERSION="$2"
WIDGETS="$APP/Contents/PlugIns/NimbraWidgets.appex"
LIBRARY="$APP/Contents/Frameworks/libNimbraWidgets.dylib"
SCRATCH="$(mktemp -d)"
trap 'rm -rf "$SCRATCH"' EXIT

mkdir -p "$WIDGETS/Contents/MacOS" "$WIDGETS/Contents/Resources" "$(dirname "$LIBRARY")"
# Widgets on the desktop came with macOS 14; an older Mac runs Nimbra without them.
# What the compiler notes of the widgets' buttons and choices (App Intents), which macOS reads
# from the bundle: Xcode does this for a project of its own.
echo '["AppIntent", "WidgetConfigurationIntent", "AppEnum"]' > "$SCRATCH/protocols.json"
BUILDS=()
for ARCH in arm64 x86_64; do
  xcrun swiftc -O -wmo -warnings-as-errors -target "$ARCH-apple-macos14.0" \
    -emit-const-values-path "$SCRATCH/widgets-$ARCH.swiftconstvalues" \
    -Xfrontend -const-gather-protocols-file -Xfrontend "$SCRATCH/protocols.json" \
    -module-name NimbraWidgets -parse-as-library -application-extension \
    -Xlinker -e -Xlinker _NSExtensionMain \
    -o "$SCRATCH/widgets-$ARCH" macos/Widgets/Widgets.swift &
  BUILDS+=($!)
  xcrun swiftc -O -warnings-as-errors -target "$ARCH-apple-macos12.0" \
    -module-name NimbraReload -parse-as-library -emit-library \
    -Xlinker -install_name -Xlinker @rpath/libNimbraWidgets.dylib \
    -o "$SCRATCH/reload-$ARCH" macos/Widgets/Reload.swift &
  BUILDS+=($!)
done
# One at a time: a failed one stops the script, which a bare "wait" would not.
for BUILD in "${BUILDS[@]}"; do wait "$BUILD"; done
lipo -create -output "$WIDGETS/Contents/MacOS/NimbraWidgets" "$SCRATCH"/widgets-*
lipo -create -output "$LIBRARY" "$SCRATCH"/reload-*
echo "$PWD/macos/Widgets/Widgets.swift" > "$SCRATCH/sources"
echo "$SCRATCH/widgets-arm64.swiftconstvalues" > "$SCRATCH/values"
SWIFTC="$(xcrun --find swiftc)"
xcrun appintentsmetadataprocessor --force --quiet-warnings \
  --output "$WIDGETS/Contents/Resources" --module-name NimbraWidgets \
  --toolchain-dir "${SWIFTC%/usr/bin/swiftc}" --sdk-root "$(xcrun --sdk macosx --show-sdk-path)" \
  --xcode-version "$(xcodebuild -version | sed -n 's/^Build version //p')" \
  --platform-family macOS --deployment-target 14.0 --target-triple arm64-apple-macos14.0 \
  --source-file-list "$SCRATCH/sources" --swift-const-vals-list "$SCRATCH/values" 2>"$SCRATCH/log" \
  || { cat "$SCRATCH/log" >&2; exit 1; }
# Without it the buttons would show and do nothing.
grep -q PressIntent "$WIDGETS/Contents/Resources/Metadata.appintents/extract.actionsdata"
# Nor would macOS offer the choice of a large Inbox widget.
grep -q InboxOptions "$WIDGETS/Contents/Resources/Metadata.appintents/extract.actionsdata"

cp assets/tray-macos.png "$WIDGETS/Contents/Resources/mark.png"
scripts/widget-strings.py "$WIDGETS/Contents/Resources"
LANGUAGES="$(cd "$WIDGETS/Contents/Resources" && printf '<string>%s</string>' *.lproj | sed 's/\.lproj//g')"
cat > "$WIDGETS/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleIdentifier</key><string>com.riangle.nimbra.widgets</string>
  <key>CFBundleName</key><string>Nimbra</string>
  <key>CFBundleDisplayName</key><string>Nimbra</string>
  <key>CFBundleExecutable</key><string>NimbraWidgets</string>
  <key>CFBundlePackageType</key><string>XPC!</string>
  <key>CFBundleShortVersionString</key><string>${VERSION}</string>
  <key>CFBundleVersion</key><string>${VERSION}</string>
  <key>CFBundleSupportedPlatforms</key><array><string>MacOSX</string></array>
  <key>CFBundleDevelopmentRegion</key><string>en</string>
  <key>CFBundleLocalizations</key><array>${LANGUAGES}</array>
  <key>LSMinimumSystemVersion</key><string>14.0</string>
  <key>NSExtension</key>
  <dict>
    <key>NSExtensionPointIdentifier</key><string>com.apple.widgetkit-extension</string>
  </dict>
</dict>
</plist>
PLIST
