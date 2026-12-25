`tiny.apk` is "Tiny App for CTS" from the Android Open Source Project (Apache License 2.0), as published with the crate `apk-info` 1.1.1. It has no code and no signature, so Android refuses to install it.

`manifests/` holds five small `AndroidManifest.xml` files in Android's binary form, made with `aapt2` for the tests of apps that consist of several APKs. `main` is version 7 of `org.example.app`; `arm64` and `english` are parts of it. `newer` is a part of version 8, and `other` a part of another app.
