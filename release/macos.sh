#!/bin/sh
# Builds Auralis.app and a drag-to-install .dmg in release/out.
#
#   release/macos.sh               for this Mac's architecture
#   release/macos.sh --universal   for Apple silicon and Intel in one app (needs both Rust targets)
#
# The app is signed ad hoc, which is enough to run it on the Mac that built it. To share it,
# set MACOS_SIGNING_IDENTITY to a "Developer ID Application" identity and notarize the .dmg.
set -eu

root=$(cd "$(dirname "$0")/.." && pwd)
version=$(sed -n 's/^version = "\(.*\)"$/\1/p' "$root/Cargo.toml" | head -n 1)
out="$root/release/out"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir -p "$out"

cd "$root"
if [ "${1:-}" = "--universal" ]; then
  cargo build --release --locked --target aarch64-apple-darwin
  cargo build --release --locked --target x86_64-apple-darwin
  lipo -create -output "$work/auralis" \
    target/aarch64-apple-darwin/release/auralis \
    target/x86_64-apple-darwin/release/auralis
  arch=universal
else
  cargo build --release --locked
  cp target/release/auralis "$work/auralis"
  case $(uname -m) in
    arm64) arch=aarch64 ;;
    *) arch=x64 ;;
  esac
fi

app="$work/Auralis.app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp "$work/auralis" "$app/Contents/MacOS/auralis"
sed "s/@VERSION@/$version/g" "$root/release/Info.plist" > "$app/Contents/Info.plist"

# The default app icon on Apple's grid: the shape fills 824 of 1024 points, the rest is clear.
iconset="$work/icon.iconset"
mkdir "$iconset"
sips -z 824 824 "$root/assets/appicons/3.png" --out "$work/body.png" > /dev/null
sips -p 1024 1024 "$work/body.png" --out "$work/icon.png" > /dev/null
for size in 16 32 128 256 512; do
  sips -z "$size" "$size" "$work/icon.png" --out "$iconset/icon_${size}x${size}.png" > /dev/null
  double=$((size * 2))
  sips -z "$double" "$double" "$work/icon.png" --out "$iconset/icon_${size}x${size}@2x.png" > /dev/null
done
iconutil -c icns "$iconset" -o "$app/Contents/Resources/icon.icns"

identity=${MACOS_SIGNING_IDENTITY:--}
if [ "$identity" = "-" ]; then
  codesign --force --sign - "$app"
else
  codesign --force --options runtime --timestamp --sign "$identity" "$app"
fi
codesign --verify --strict "$app"

stage="$work/dmg"
mkdir "$stage"
cp -R "$app" "$stage/"
ln -s /Applications "$stage/Applications"
dmg="$out/Auralis_${version}_${arch}.dmg"
hdiutil create -volname Auralis -srcfolder "$stage" -format UDZO -ov "$dmg" > /dev/null

rm -rf "$out/Auralis.app"
cp -R "$app" "$out/"
echo "Ready: $out/Auralis.app and $dmg"
