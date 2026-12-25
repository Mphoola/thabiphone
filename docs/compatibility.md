# Compatibility

| Area | Status |
| --- | --- |
| macOS on Apple Silicon | Primary target, macOS 14.5 or later |
| macOS on Intel | Not planned |
| Windows x86_64 | Later. See below |
| Android versions | 14 and 17 on ARM64. ThabiPhone's engine refuses versions it was not tested with |
| Play Store and Google Play services | With one of the two Android 14 images that ThabiPhone can download, or the Android 17 image of Android Studio. See below |
| APK files | Yes, also test builds. The app must support the device's processor and Android version |
| XAPK, APKS and APKM files | Yes. ThabiPhone installs only the parts that fit the phone. See below |
| Apps with only 32-bit ARM or Intel code | No. The phone is a 64-bit ARM device, and ThabiPhone says so before installing |
| Other files | Dropped on a window, they are copied into the phone's Download folder |

**Why macOS 14.5:** the interface uses the CSS `light-dark()` function, which arrived in Safari 17.5. macOS 14.5 is the first system that ships it.

## Apps in several parts

XAPK (APKPure), APKS (Google's bundletool and SAI) and APKM (APKMirror) are zip archives with one main APK and further APKs, called splits. XAPK and APKM have no official description, and their makers do not agree on the description file inside. ThabiPhone therefore reads what every APK says about itself, as Android does.

- **Chosen for the phone:** the best processor and screen density, and the phone's languages. An app in another language needs that language set in Android first, then installing again.
- **Always installed:** features, and parts ThabiPhone does not know.
- **Large data files (OBB)** go into the app's own folder. The app can read them there but not change them, because they belong to adb.
- **Refused with a reason:** encrypted files, such as old APKM files, and archives whose parts belong to different apps or versions.
- **Not covered:** app data (`Android/data`) inside an XAPK is ignored.

## Play Store

ThabiPhone does not ship an Android of its own. It reads the images that Android Studio has installed where they are. It never copies, changes or removes them, because [Google's terms](https://developer.android.com/studio/terms) do not allow copying (3.4). The terms allow use only to develop apps (3.1), and everyday private use is not clearly covered. If Android Studio removes the image, the phone stays in the list and says that its Android is gone.

Tested on 23 December 2026 with `android-37.1/google_apis_playstore_ps16k`, revision 6, and engine 35.3.8: starting, picture, the Play Store up to its sign-in, installing an XAPK, an app reading its large data file, saving and continuing, shutting down.

Tested on 24 December 2026 with Android 14 (`google_apis_playstore`, revision 14) from ThabiPhone's own list and 2 GB: the same steps. A new phone gets this image first, because it needs less memory.

- **First start of Android 14:** Android sets itself up for some minutes and videos stutter badly. They run well after the next start.
- **Old apps in the Android 14 image:** its YouTube 18.18 does not play until it is updated in the Play Store. Its Chrome 113 crashed its graphics process with Vulkan, which is now off. Newer versions were not tested.
- **Vulkan:** off for each device unless "Vulkan graphics for some games" is on. Games that need it do not work without it. [Why](performance.md).
- **Not tested:** signing in, installing from the Play Store, games, sound and camera.
- **Memory:** Android 17 gets at least 3 GB. The newer emulator 36.6.11 raised it to 4 GB, but our engine does not. Tried for a few minutes with the home screen, the Play Store and YouTube, without a crash. Games were not tried.
- **Newer engine expected:** the image asks for emulator 36.5.11. Our engine warns that it lacks `QemuCameraSensorOrientation` and `VulkanVirtualQueue`.
- **16 KB memory pages:** Android tells once that an older app was not made for them, and then runs it in a compatible mode. Some older apps may still fail.
- **Emulator checks:** apps can ask Google whether the phone is genuine. Some banking apps and games refuse to run.

## Windows

Windows computers run x86_64 Android, not ARM64, so Windows gets its own engine and measurements.

Phases 1 to 8 pass `cargo check` for `x86_64-pc-windows-gnu`, run on Linux on 23 December 2026.

The WHPX check is not written, so Windows would show the hypervisor state as "unknown". ThabiPhone has not been run on Windows.
