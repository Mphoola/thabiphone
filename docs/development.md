# Development

How to build ThabiPhone from source, run its tests and find its files.

## What you need

- macOS 14.5 or later on Apple Silicon
- Xcode Command Line Tools: `xcode-select --install`
- Node.js 22.12 or later
- Rust 1.95 or later
- For the home app only: Java, and from an Android SDK the build tools and the platform `android-34`
- The packages of the engine and adb, see below

### The engine and adb

Both are built from public source by GitHub Actions in [thabiphone-engine](https://github.com/Mphoola/thabiphone-engine). `scripts/engine.js` names the two runs, the files and their checksums. It never downloads anything. GitHub gives them only to people who are signed in, and deletes them 90 days after the run (in March 2027 for these two). With GitHub's command line tool [`gh`](https://cli.github.com):

```bash
mkdir -p src-tauri/target/engine-trial/download src-tauri/target/engine-trial/adb/download
```

```bash
gh run download 51795407216 -R Mphoola/thabiphone-engine -n engine-darwin-aarch64 -D src-tauri/target/engine-trial/download
```

```bash
gh api repos/Mphoola/thabiphone-engine/actions/artifacts/17694014019/zip > src-tauri/target/engine-trial/adb/download/adb-darwin-aarch64.zip
```

The two files must then be here:

| File | Folder |
| --- | --- |
| `sdk-repo-darwin_aarch64-emulator-3.zip` | `src-tauri/target/engine-trial/download/` |
| `adb-darwin-aarch64.zip` | `src-tauri/target/engine-trial/adb/download/` |

`npm run engine` then checks them and prepares `src-tauri/engine`. Once that folder is complete, the packages are no longer needed.

## Run

```bash
npm install
npm run engine      # needed once
npm run tauri dev
```

The first run compiles all Rust packages, so it takes much longer than later runs.

## Build the installer

```bash
npm run home        # needed once, and after changes in android/home
npm run installer   # writes the app and a .dmg to src-tauri/target/release/bundle/
```

The app carries the engine and adb, but not Android. It has an ad-hoc signature and is not notarized by Apple.

## Tests

| Command | What it does |
| --- | --- |
| `npm test` | Tests of the interface |
| `npm run test:rust` | Rust tests, without Android |
| `npm run lint:rust` | Formatting and lints |
| `npm run test:boot` | Starts real Android, with picture and sound |
| `npm run test:saved` | Saves Android and goes on from there |
| `npm run test:apps` | Installs and uses a real app. Also needs `THABIPHONE_TEST_APKS`, see `src-tauri/tests/apps.rs` |
| `npm run test:play` | Opens the Play Store up to its sign-in |
| `npm run bench` | Measures the engine |

The tests with real Android need the engine and an Android 14 image in the Android SDK. `THABIPHONE_TEST_IMAGE=<image folder>` chooses another image. `test:play` needs one with the Play Store.

## Where ThabiPhone keeps its files

| What | Where |
| --- | --- |
| Settings database | `~/Library/Application Support/com.thabiphone.desktop/thabiphone.db` |
| Downloaded Android images | `~/Library/Application Support/com.thabiphone.desktop/images/` |
| Devices, with everything in them | `~/Library/Application Support/com.thabiphone.desktop/devices/` |
| adb's key and log, and the engine's own settings | `~/Library/Application Support/com.thabiphone.desktop/engine/` |
| Screenshots | `~/Pictures/ThabiPhone/` |
| Recordings | `~/Movies/ThabiPhone/` |
| Shared folder, if it is on | `~/ThabiPhone/` |
| Android apps added to the Mac | `~/Applications/ThabiPhone Apps/` |
| Logs, one file a day, kept for seven days | `~/Library/Logs/com.thabiphone.desktop/` |

## Variables for development

They only work in a debug build. A release ignores them.

| Variable | Effect |
| --- | --- |
| `THABIPHONE_SDK` | Uses the emulator and images of this Android SDK instead of ThabiPhone's engine |
| `THABIPHONE_ADB` | Uses this adb program |

Start with `THABIPHONE_LOG=debug npm run tauri dev` for more detailed logs.
