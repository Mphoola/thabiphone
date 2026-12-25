# Virtualization

## ThabiPhone's own engine

ThabiPhone runs Android with its own build of the Android Emulator, version 35.3.8. [`Mphoola/thabiphone-engine`](https://github.com/Mphoola/thabiphone-engine) holds the recipe, and GitHub Actions run 51795407216 (build 3) built it from Google's public source, branch `emu-36-1-release`. `hub-provenance.json` and `hub-source-manifest.xml` in the engine name every source project and patch.

`npm run engine` checks the package against the checksums in `scripts/engine.js`, leaves out what ThabiPhone does not use and puts the rest into `src-tauri/engine`. It also signs five disk tools that the build left unsigned, because macOS ends unsigned programs at once. That folder is not in the repository. That takes it from 574 MB to 231 MB. The left-out parts are programs for 32-bit Android, build tools, extra network programs and software drawing. Without them Android 14 booted with no crash, and Bluetooth, Wi-Fi and the internet worked (one start, 23 December 2026). `netsimd` stays, because Android's Bluetooth app crashed without it.

- The engine only accepts a home folder that has `platforms` and `platform-tools`, so the script creates both. Images outside that folder are named with their full path.
- Only Android 14 and 17 have been tested with this engine, so other versions are refused when a phone is created. The rule is `TESTED_APIS` in `android_emulator/mod.rs`.
- A saved state belongs to one build of the engine. Builds 1 to 3 have the same version, so ThabiPhone also compares the build number and starts Android normally when it differs.
- An older engine can damage the disks of a newer one. Each phone has a file `engine-version` with the engine that started it last. A phone of a newer engine is refused. Older phones have no such file; then the saved state or the log tells the version. If neither does, ThabiPhone's engine leaves the phone closed.
- Android must be drawn by the graphics chip. If the engine's log names a software renderer, ThabiPhone stops Android and says why.

### adb

adb is an own build too, version 37.0.1 from the public [android-tools](https://github.com/nmeum/android-tools) source, made by GitHub Actions run 51409063680. It only needs libraries of macOS. `npm run engine` checks it and puts it into `platform-tools`, next to its licences and `sources.txt`. An installed adb never takes its place.

The engine creates `.emulator_console_auth_token` in the home folder if it is missing. Other emulators use the same file, and no variable moves it.

### Licence duties

The engine contains QEMU under GPL version 2 and parts under other licences. Every released ThabiPhone must come with the notices and with the complete matching source, including the recipe and patches. The script keeps all notice, licence and source files. This is a reading of the licences, not legal advice.

### Still from Google during development

| Part | Now | Before a release |
| --- | --- | --- |
| Android image | From the installed SDK, or downloaded from Google by the user | The same. ThabiPhone does not ship Android |

The [Android SDK terms](https://developer.android.com/sdk/terms) allow use only to develop applications (3.1) and forbid redistribution (3.4).

## Proven by hand on 22 December 2026

MacBook Air M2, 8 GB, macOS 26.7.3, emulator 36.6.11, Android 14 `google_apis` ARM64 image, no window. This was run from the command line, not through ThabiPhone.

- Android booted: `sys.boot_completed` was 1, `uname -m` gave `aarch64`, and a screenshot showed the home screen.
- Acceleration was on. The log says `Hypervisor.Framework OS X Version 26.7`, and the engine ran with `-enable-hvf`.
- Rendering used the Mac's GPU without a window. Android reported `Android Emulator OpenGL ES Translator (Apple M2)`.
- The emulator ended with exit code 0 and left no helper processes.
- Asked for 2048 MB, the emulator gave Android 2560 MB. ThabiPhone logs both values.
- `boot_completed` comes before the home screen is visible: usually 1.4 to 3 seconds, and 4 to 8 seconds in three of eight starts.

Measurements are in [performance.md](performance.md).

## Proven through ThabiPhone on 23 December 2026

`npm run test:boot` starts Android with ThabiPhone's own Rust code and the same emulator and image. It checks acceleration, the boot, real frames, pause and resume, and a clean shutdown while Android is running, paused and still starting. It also checks that a setting written just before shutdown is still there after the next boot.

## How ThabiPhone controls it

`engine/android_emulator` is the only module that knows about this emulator.

- Each device has its own folder. ThabiPhone never reads or changes the user's own virtual devices.
- `-accel on` makes the emulator refuse to start without acceleration. After boot, ThabiPhone also asks the running device and stops it if no hypervisor is reported.
- Control and frames use the emulator's gRPC port with `-grpc-use-token`. The token comes from a file that only the user can read, and is matched to the port of this run. The ports seen in the hand test listened only on this computer.
- Input uses one `streamInputEvent` stream for each device. Rotation, the clipboard and screenshots use the same interface.
- `streamClipboard` answers only when the first text is copied, so ThabiPhone does not wait for that call.
- When Android sleeps, the stream sends a black picture and then nothing. The empty image that the emulator's interface file describes never came. The Power key wakes Android; the key `WakeUp` does not.
- Frames are sent in full over gRPC. Sharing them through a file could crash on Apple Silicon before emulator 37.2.12.
- Shutdown runs Android's own `svc power shutdown` through adb, for this one device only. It kept the last written setting in all 12 tries. The emulator's gRPC shutdown and `reboot -p` are faster but lost data. A clean shutdown takes about 10 to 26 seconds.
- Below 2560 MB, ThabiPhone passes the emulator's `-lowram` option. Without it, the emulator raises the memory to 2560 MB. Android then runs as a low-memory device, which can turn off some system features. Heavy apps have not been tested.
- The `netsimd` helper stays on. Without it, Android's Bluetooth app crashed.
- The frame rate of a device is written to the emulator's `hw.lcd.vsync` setting.
- The emulator's output goes to `engine.log` in the device's folder.

## Saved states

`snapshot.rs` lets a device continue where it was. The emulator writes the state: `adb emu avd snapshot save` answers `OK` when it is complete, and `adb emu kill` ends the emulator.

- ThabiPhone runs `sync` in Android first. If the state cannot be used later, Android boots from its disks as after a power cut.
- A state is used once. Android goes on writing to its disks after it continues, and in a test on the Mac, loading the same state again lost a file written in between. ThabiPhone therefore deletes its own mark before the start.
- The mark is the file `saved-state`. It holds the emulator's version, the image's revision, the virtual hardware and the size of every file of the state. If anything differs, Android boots.
- The emulator does not always recover from a damaged state. When the files kept their size, it noticed the damage and booted. With a shortened `ram.bin` it crashed after about 5 seconds, with and without `-force-snapshot-load`. If the engine ends or takes more than 60 seconds while it loads a state, ThabiPhone deletes the state and boots Android at once.
- Before saving, ThabiPhone has the emulator delete the state it continued from. Otherwise the emulator changes that state's file in small pieces, which took about two seconds longer each time.
- The emulator keeps pictures of a loaded state that no app owns any more, and saves them again. Fewer are left when Android's screen is off, so ThabiPhone turns it off before saving and on again after the start. A phone with a screen lock therefore asks for its code at every start, as a computer does.
- `npm run test:saved` checks all of this with real Android.

## Why this engine

The user chose the Android Emulator built from source on 23 December 2026. Cuttlefish on Mac was the alternative. It would have needed a new backend, while the emulator keeps the interface that ThabiPhone already uses.

The branch `emu-master-dev` stopped in March 2025. `emu-main-dev` is active, and our build uses the release branch `emu-36-1-release`.

Sources: [Meta's article](https://engineering.fb.com/2026/11/13/android/cuttlefish-on-mac/), [cuttlefish-wearables](https://github.com/facebookincubator/cuttlefish-wearables), [cuttlefish-runner](https://github.com/marcprux/cuttlefish-runner), [emulator Mac guide](https://android.googlesource.com/platform/external/qemu/+/emu-master-dev/android/docs/DARWIN-DEV.md).

## Still open

- What a lean image without Google services saves. The user chose not to download one for now.
- Android 15 and later with our own engine.
- Moving to a newer source version. Phones of the newer engine then cannot go back.
