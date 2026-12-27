#!/bin/sh
# Compile the small Storage Access Framework Activity and add its declaration
# to cargo-apk's generated manifest. Called by both APK and AAB packaging.
set -eu
root=$(cd "$(dirname "$0")/../.." && pwd)
manifest=$1
out=$2
android_jar=$3
tools=$4
mkdir -p "$out/classes" "$out/dex"
python3 - "$manifest" "$out/AndroidManifest.xml" <<'PY'
import sys
import xml.etree.ElementTree as ET
ns = "http://schemas.android.com/apk/res/android"
ET.register_namespace("android", ns)
tree = ET.parse(sys.argv[1])
app = tree.getroot().find("application")
if app is None:
    raise ValueError("Android manifest has no application")
app.set(f"{{{ns}}}hasCode", "true")
ET.SubElement(app, "activity", {
    f"{{{ns}}}name": "com.lonje.froxel.VoxPickerActivity",
    f"{{{ns}}}exported": "false",
    f"{{{ns}}}theme": "@android:style/Theme.Translucent.NoTitleBar",
    f"{{{ns}}}configChanges": "orientation|keyboardHidden|screenSize|screenLayout|smallestScreenSize|density|uiMode|fontScale|locale|layoutDirection",
})
tree.write(sys.argv[2], encoding="utf-8", xml_declaration=True)
PY
javac --release 8 -classpath "$android_jar" -d "$out/classes" \
  "$root/packaging/android/java/com/lonje/froxel/VoxPickerActivity.java"
jar cf "$out/picker.jar" -C "$out/classes" .
"$tools/d8" --min-api 24 --lib "$android_jar" --output "$out/dex" "$out/picker.jar"
test -s "$out/dex/classes.dex"
