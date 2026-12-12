#!/bin/bash
# make_template.sh <libpocketnative.so> <out.apk> [assets dir]
#
# The single-game APK template the kit makes each game's APK from, with the
# SDK's build tools as make_apk.sh uses them (BUILD_TOOLS_BIN, ANDROID_JAR):
# AndroidManifest.single.xml with the package pn.single.placeholder and the
# label PN_SINGLE_LABEL, the app's resources, its Java classes and the
# engine in lib/arm64-v8a. Not signed and carrying no game: the kit puts the
# game in, names it, and signs it with the user's own key
# (recompiler/src/apk.rs).
set -euo pipefail

engine="$1" out="$2" assets="${3:-}"
here="$(cd "$(dirname "$0")" && pwd)"
version=$(sed -n 's/^version = "\(.*\)"$/\1/p' "$here/../../Cargo.toml" | head -1)
IFS=. read -r major minor patch <<< "$version"
code=$((major * 1000000 + minor * 1000 + patch))

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
sed -e "s|@PACKAGE@|pn.single.placeholder|g" -e "s|@VERSION_CODE@|$code|" -e "s|@VERSION@|$version|" \
    -e "s|@LABEL@|PN_SINGLE_LABEL|" "$here/AndroidManifest.single.xml" > "$work/AndroidManifest.xml"

"$BUILD_TOOLS_BIN/aapt2" compile --dir "$here/res" -o "$work/res.zip"
# the icons stay uncompressed, for the kit to put the game's in their place
# the licenses go in assets/, when given; the kit adds the game beside them
extra=()
[ -n "$assets" ] && extra=(-A "$assets")
"$BUILD_TOOLS_BIN/aapt2" link -o "$work/template.apk" --manifest "$work/AndroidManifest.xml" -I "$ANDROID_JAR" --no-compress png "${extra[@]}" "$work/res.zip"
mkdir -p "$work/classes" "$work/dex"
mapfile -t sources < <(find "$here/java" -name '*.java')
javac -nowarn --release 11 -classpath "$ANDROID_JAR" -d "$work/classes" "${sources[@]}"
mapfile -t classes < <(find "$work/classes" -name '*.class')
"$BUILD_TOOLS_BIN/d8" --min-api 30 --lib "$ANDROID_JAR" --output "$work/dex" "${classes[@]}"
(cd "$work/dex" && zip -q "$work/template.apk" classes.dex)
mkdir -p "$work/lib/arm64-v8a"
cp "$engine" "$work/lib/arm64-v8a/libpocketnative.so"
(cd "$work" && zip -q -r -0 template.apk lib)
cp "$work/template.apk" "$out"
echo "== $out"
