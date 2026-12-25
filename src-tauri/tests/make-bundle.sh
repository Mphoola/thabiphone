#!/bin/sh
# Makes calculator.xapk for `npm run test:apps` from Fossify Calculator 1.4.0:
# a main part, splits that fit and splits that do not, and a data file. Also
# makes reader.apk, an app that logs the checksum of its own data files.
# It downloads nothing. It needs Android's build tools and Java, and signs with
# a key that it makes and deletes again.
#
# Usage: make-bundle.sh <folder with org.fossify.math_10.apk> [<Android SDK>]
set -eu
apks=$(cd "$1" && pwd)
sdk=${2:-$HOME/Library/Android/sdk}
tools=$sdk/build-tools/34.0.0
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
cd "$work"

keytool -genkeypair -keystore key -storepass android -alias test -keyalg RSA \
  -validity 1000 -dname CN=test 2>/dev/null
finish() {
  "$tools/zipalign" -p 4 "$1" aligned
  "$tools/apksigner" sign --ks key --ks-pass pass:android --out "bundle/$2" aligned
  rm aligned
}
split() { # name, processor or nothing
  printf '%s' "<manifest xmlns:android=\"http://schemas.android.com/apk/res/android\"
    package=\"org.fossify.math\" android:versionCode=\"10\" split=\"config.$1\" configForSplit=\"\">
    <application android:hasCode=\"false\" android:extractNativeLibs=\"false\"/></manifest>" > AndroidManifest.xml
  "$tools/aapt2" link --manifest AndroidManifest.xml -I "$sdk/platforms/android-34/android.jar" -o split.apk
  if [ -n "${2:-}" ]; then
    unzip -q "$apks/org.fossify.math_10.apk" "lib/$2/*"
    zip -q -0 -r split.apk "lib/$2"
    rm -r lib
  fi
  finish split.apk "config.$1.apk"
  rm split.apk
}

mkdir -p bundle/Android/obb/org.fossify.math
cp "$apks/org.fossify.math_10.apk" base.apk
zip -q -d base.apk 'lib/*' 'META-INF/*'
finish base.apk org.fossify.math.apk
split arm64_v8a arm64-v8a
split armeabi_v7a armeabi-v7a
split xhdpi
split xxhdpi
split en
split fr
rm -f bundle/*.idsig
head -c 3000000 /dev/urandom > bundle/Android/obb/org.fossify.math/main.10.org.fossify.math.obb
echo '{"xapk_version":2,"package_name":"org.fossify.math"}' > bundle/manifest.json
rm -f "$apks/calculator.xapk" "$apks/reader.apk"
(cd bundle && zip -q -r "$apks/calculator.xapk" .)

cat > Reader.java <<'END'
package com.thabiphone.reader;

public class Reader extends android.app.Activity {
    @Override
    protected void onCreate(android.os.Bundle state) {
        super.onCreate(state);
        java.io.File[] files = getObbDir().listFiles();
        if (files == null) files = new java.io.File[0];
        for (java.io.File file : files) {
            String answer;
            try {
                byte[] sum = java.security.MessageDigest.getInstance("SHA-1")
                    .digest(java.nio.file.Files.readAllBytes(file.toPath()));
                answer = String.format("%040x", new java.math.BigInteger(1, sum));
            } catch (Exception error) {
                answer = error.toString();
            }
            android.util.Log.i("ThabiPhoneReader", file.getName() + " " + answer);
        }
    }
}
END
cat > AndroidManifest.xml <<'END'
<manifest xmlns:android="http://schemas.android.com/apk/res/android" package="com.thabiphone.reader"
    android:versionCode="1" android:versionName="1">
    <uses-sdk android:minSdkVersion="26" android:targetSdkVersion="34"/>
    <application android:label="Reader">
        <activity android:name=".Reader" android:exported="true">
            <intent-filter>
                <action android:name="android.intent.action.MAIN"/>
                <category android:name="android.intent.category.LAUNCHER"/>
            </intent-filter>
        </activity>
    </application>
</manifest>
END
library=$sdk/platforms/android-34/android.jar
javac --release 11 -cp "$library" -d classes Reader.java
"$tools/d8" --min-api 26 --lib "$library" --output . classes/com/thabiphone/reader/Reader.class
"$tools/aapt2" link --manifest AndroidManifest.xml -I "$library" -o reader.apk
zip -q reader.apk classes.dex
finish reader.apk reader.apk
mv bundle/reader.apk "$apks/reader.apk"
echo "made: $apks/calculator.xapk and reader.apk"
