#!/bin/sh
# Build a local development app bundle. A certificate-based signing identity
# is needed for privacy approvals to survive changes to the executable.
set -eu
cd "$(dirname "$0")/.."
export MACOSX_DEPLOYMENT_TARGET=14.0
cargo build --locked
bundle="$PWD/target/Ansfel.app"
signing_identity="${ANSFEL_SIGNING_IDENTITY:--}"
mkdir -p "$bundle/Contents/MacOS"
# Replace the inode rather than truncate an executable a previous app may use.
cp target/debug/ansfel "$bundle/Contents/MacOS/ansfel.new"
mv -f "$bundle/Contents/MacOS/ansfel.new" "$bundle/Contents/MacOS/ansfel"
cat > "$bundle/Contents/Info.plist" <<'PLIST'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleName</key><string>Ansfel</string>
<key>CFBundleDisplayName</key><string>Ansfel</string>
<key>CFBundleIdentifier</key><string>com.ansfel.organizer</string>
<key>CFBundleExecutable</key><string>ansfel</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>0.1.0</string>
<key>CFBundleVersion</key><string>1</string>
<key>LSMinimumSystemVersion</key><string>14.0</string>
<key>NSHighResolutionCapable</key><true/>
<key>NSScreenCaptureUsageDescription</key><string>Ansfel uses window metadata to show your Dofus character names.</string>
</dict></plist>
PLIST
codesign --force --sign "$signing_identity" "$bundle"
codesign --verify --strict "$bundle"
if [ "$signing_identity" = '-' ]; then
    printf '%s\n' 'Local ad-hoc build: changing the executable changes its privacy identity.'
    printf '%s\n' 'If approval stops working despite its switch being on, remove the stale Ansfel entry and add this app again.'
    printf '%s\n' 'Use ANSFEL_SIGNING_IDENTITY with an installed Apple signing certificate to retain identity across rebuilds.'
fi
printf 'Built %s\n' "$bundle"
