<img src="src-tauri/icons/128x128@2x.png" alt="ThabiPhone's icon: a phone that shows a sunset at a lake" width="96">

# ThabiPhone

**Android on your computer, as a desktop with real windows.** ThabiPhone is a lightweight Android emulator for macOS and Windows. It brings its own engine, so you need neither Android Studio nor an Android SDK to use it.

- **For everyday apps:** the Play Store, windows you can move and resize, sound, your keyboard and trackpad.
- **For app developers:** Expo, React Native and `adb` find the running phone by themselves.
- **Light on purpose:** one phone at a time, nothing left running after you close it, and new features that cost nothing until you switch them on.

<img src="docs/images/desktop-with-windows.webp" alt="ThabiPhone on a Mac: Android's clock and settings in two windows, in front of a photo of Lake Malawi, with a dock below" width="100%">

> [!NOTE]
> ThabiPhone is young, and made by one person.
> - **macOS** is the main version. It is built, tested and used every day on a MacBook Air M2 with 8 GB of memory.
> - **Windows** is an early test version. Real Android starts, shows its desktop, takes input and files, saves and continues on GitHub's Windows machines, but nobody has tried it on an ordinary Windows 10 or 11 computer yet.

| | macOS | Windows |
| --- | --- | --- |
| State | In daily use | Early test version |
| Processor | Apple Silicon | Intel or AMD, 64-bit |
| Virtual machine | Apple's hypervisor | Windows Hypervisor Platform |
| How to get it | [Build it](#macos) | [Download the test installer](#windows) |

**Contents:** [Pictures](#pictures) · [Features](#features) · [Requirements](#requirements) · [Install](#install) · [First start](#first-start) · [How it works](#how-it-works) · [Speed](#speed) · [Known limits](#known-limits) · [Build from source](#build-from-source) · [Roadmap](#roadmap) · [Licences and credits](#licences-and-credits)

## Pictures

### On macOS

<table>
  <tr>
    <td width="50%"><img src="docs/images/all-apps.webp" alt="A panel with a search field and the icons of all Android apps" width="100%"><br><b>All apps</b>, with search</td>
    <td width="50%"><img src="docs/images/recent-apps.webp" alt="Settings and Clock as two cards with a Close all button below" width="100%"><br><b>Recent apps</b>, with "Close all"</td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/images/maximized-app.webp" alt="Android's settings filling the whole window, with a list on the left and details on the right" width="100%"><br><b>An app in the full window</b></td>
    <td width="50%"><img src="docs/images/mini-window.webp" alt="A small ThabiPhone window with two Android windows inside and a button to make it large again" width="100%"><br><b>Mini window</b>, always on top</td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/images/wallpapers.webp" alt="Five drawn lake scenes and eight photos of Lake Malawi to choose from" width="100%"><br><b>Wallpapers</b> of Lake Malawi</td>
    <td width="50%"><img src="docs/images/power-menu.webp" alt="A menu with Lock, Sleep, Restart and Shut down" width="100%"><br><b>Power menu</b></td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/images/sign-in.webp" alt="Date and time above a field for the PIN, in front of a lake photo" width="100%"><br><b>Sign-in</b> for a phone with a PIN</td>
    <td width="50%"><img src="docs/images/opening.webp" alt="The name ThabiPhone over a sunset at the lake, with a progress line" width="100%"><br><b>Opening</b></td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/images/devices.webp" alt="The Devices page in the dark look, with a running phone and what it uses" width="100%"><br><b>Devices</b>, and what they use</td>
    <td width="50%"><img src="docs/images/devices-light.webp" alt="The same page in the light look" width="100%"><br><b>Light look</b></td>
  </tr>
</table>

<details>
<summary>Settings</summary>

<img src="docs/images/settings.webp" alt="The Settings page with the look, starting, saving and eco mode" width="70%">

</details>

### On Windows

<table>
  <tr>
    <td width="50%"><img src="docs/images/windows/two-windows.webp" alt="ThabiPhone on Windows: Android's settings and clock in two windows, in front of the drawn lake, with the dock below" width="100%"><br><b>Apps in windows</b></td>
    <td width="50%"><img src="docs/images/windows/all-apps.webp" alt="A panel with a search field and the icons of all Android apps" width="100%"><br><b>All apps</b>, with search</td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/images/windows/recent-apps.webp" alt="Clock and Settings as two cards with a Close all button below" width="100%"><br><b>Recent apps</b>, with "Close all"</td>
    <td width="50%"><img src="docs/images/windows/devices.webp" alt="The Devices page with a running phone and what it uses" width="100%"><br><b>Devices</b>, and what they use</td>
  </tr>
</table>

These were taken on one of GitHub's machines with Windows Server 2025, with an Android without Google's apps. That machine has no graphics chip.

<details>
<summary>The first start on Windows</summary>

<img src="docs/images/windows/first-start.webp" alt="The first screen: Android 14 can be downloaded with or without the Play Store" width="45%">

</details>

## Features

### An Android desktop

- Android apps in windows that you can move, resize, maximize and close
- A dock, a searchable list of all apps, and recent apps with "Close all"
- Lake Malawi wallpapers, or a picture of your own
- Full screen, a mini window that stays above everything else, and an upright phone for those who prefer one
- Lock, sleep, restart and shut down from one power button, and a sign-in screen for phones with a PIN, password or pattern

### Every day

- Install apps from the Play Store, or drop an APK, XAPK, APKS or APKM file on the window
- Put single Android apps among your Mac's own apps and into its Dock
- The computer's screen stays on while a video plays in Android
- A shared folder between the Mac and Android, screenshots, and screen recording with sound
- Notifications of the Android apps you choose, shown by macOS
- The Mac's camera and microphone for Android apps

The shared folder, notifications, camera and microphone are off until you switch them on.

Some of these exist only on macOS so far: apps in the Dock, the shared folder, screen recording, notifications, and a screen that stays on during a video. On Windows, camera, microphone and sound have not been tried.

### Light and fast

- **Quick start:** ThabiPhone saves Android when you close it and goes on from there
- **Eco mode:** while you work in another app, Android uses only the Mac's efficiency cores
- **Sleep:** Android pauses after ten minutes without use, unless it plays or downloads something
- **Disk space comes back:** the space of files you delete in Android returns to the Mac

### For developers

Switch on **Developer mode** in Settings. The phone then appears in the usual `adb`, and Metro's port 8081 is already connected:

```bash
npx expo start   # then press a
```

## Requirements

| | macOS | Windows |
| --- | --- | --- |
| Processor | Apple Silicon (M1 or later), not Intel | Intel or AMD, 64-bit, with virtualization |
| System | macOS 14.5 or later | Windows 10 or 11, 64-bit |
| Memory | 8 GB. Android gets 2 GB of it by default | 8 GB, not measured yet |
| Free space | About 10 GB to begin with | About 14 GB to begin with |
| Internet | For the first start, to download Android from Google (about 1.5 GB) | The same |

Your apps and files need more space.

## Install

### Windows

The test installer is made on GitHub with each change.

1. Sign in to GitHub, which only gives these files to people who are signed in. Open the [Windows builds](https://github.com/Mphoola/thabiphone/actions/workflows/windows.yml?query=is%3Asuccess), choose the newest one, and download **ThabiPhone-Windows-test** at the bottom of its page.
2. Extract the zip file and open the installer in it.
3. The installer is not signed, so Windows can warn about an unknown publisher. If you trust it, choose **More info > Run anyway**.
4. Android needs **Windows Hypervisor Platform**, a part of Windows that is usually off. The installer offers to switch it on: choose **Yes**, allow it when Windows asks, and restart the computer once. If it is on already, you are not asked.

BlueStacks before version 5.20 can have trouble with that feature, so update it first. You can switch the feature off again under **Turn Windows features on or off** in the Start menu.

If ThabiPhone says that virtualization is switched off, look in **Task Manager > Performance > CPU**. It is switched on in the computer's BIOS or UEFI settings, often under the name Intel Virtualization Technology or SVM Mode.

Keep nothing important in a phone of the test version: a later installer may not be able to go on with it.

### macOS

There is no installer to download yet. [Build it from source](#build-from-source), then open the `.dmg` and drag ThabiPhone to Applications.

ThabiPhone is not notarized by Apple. If macOS blocks a copy that you got from somewhere else, and you trust its source, you can allow it under **System Settings > Privacy & Security**.

## First start

1. Open ThabiPhone. If no suitable Android is on your computer, it offers to download Android 14 with the Play Store from Google.
2. Read and accept Google's licence. ThabiPhone checks the size and checksum of the download before it uses it.
3. ThabiPhone creates your phone and starts it. Android sets itself up for some minutes the first time and can stutter until it is done.

Only install APK files from sources you trust. ThabiPhone does not check whether an app is safe.

## How it works

```mermaid
flowchart LR
    you([You]) <--> app
    subgraph computer [Your computer]
        app["<b>ThabiPhone</b><br/>windows, dock, settings<br/>Rust, Tauri, Vue"]
        engine["<b>Engine</b><br/>a virtual phone<br/>Android Emulator, QEMU"]
        android["<b>Android 14</b><br/>downloaded from Google"]
        app <-->|"pictures, input, adb"| engine
        engine --- android
    end
```

- **ThabiPhone** is the app you see. It starts and stops the engine, shows Android's picture and sends it your clicks and keys.
- **The engine** is a virtual phone. It uses the hypervisor of the system, Apple's or the Windows Hypervisor Platform, so Android's code runs directly on the processor: Android for ARM on a Mac, and Android for Intel and AMD on Windows. It is an own build of the open-source Android Emulator, made from public source in its own repository, **[thabiphone-engine](https://github.com/Mphoola/thabiphone-engine)**. Two changes there are for ThabiPhone, both proven on macOS: Android starts about four seconds sooner, and the space of files you delete in Android returns to the Mac.
- **Android** is not part of ThabiPhone. It comes from Google, after you have accepted Google's licence.

More in [Architecture](docs/architecture.md) and [Virtualization](docs/virtualization.md).

## Speed

ThabiPhone 0.1.7 on a MacBook Air M2 with 8 GB, on battery, with a desktop phone that has 2 GB and 2 cores. Measured on 25 December 2026.

| | Result | Runs |
| --- | --- | --- |
| Quick start, until Android is ready | 2.5 to 3.2 s | 6 |
| Full start, until Android is ready | 7.2 s | 1 |
| Closing after a quick start, with saving | 4.4 to 5.0 s | 6 |
| Memory of the engine after a quick start | 2.8 GB | 6 |
| Late pictures, in an app that moves all the time | 0 of about 450 | 1 |

These are the results of one Mac and one kind of phone. Nothing has been measured on an ordinary Windows computer yet. The method, every run and earlier versions are in [Performance](docs/performance.md), along with a comparison of the engine with Google's emulator.

## Known limits

- **Not every app runs.** Apps can ask Google whether a phone is genuine. Some banking apps and games refuse to run on any emulator.
- **On a Mac, 64-bit ARM apps only.** Apps with only 32-bit or Intel code cannot be installed. On Windows, Google's Android with the Play Store also runs apps made for ARM, but Android without Google does not.
- **Little experience with games.** Games that need Vulkan do not run unless you switch Vulkan on for the phone.
- **One phone at a time.** You can create several, but only one runs.
- **Android sees one camera,** at the back.
- **Android 14 and 17 only.** Android 17 needs 3 GB of memory and an image that Android Studio has installed.

- **Windows is new.** Apart from what is listed under [Features](#features), sound, speed and full screen are not proven there. [Windows](docs/windows.md) has the details.

See [Compatibility](docs/compatibility.md) for what was tested and what was not.

## Build from source

On a Mac you need the Xcode Command Line Tools, Node.js 22.12 or later, Rust 1.95 or later, and the packages of the engine and adb. [Development](docs/development.md) explains where they go, and lists all tests and options.

```bash
npm install
npm run engine      # checks and prepares the engine and adb
npm run home        # builds the small home app that runs in Android
npm run installer   # writes ThabiPhone.app and a .dmg
```

For Windows, [the workflow](.github/workflows/windows.yml) shows every step, from the engine to the installer.

To run and check the project while you work on it:

```bash
npm run tauri dev
npm test            # interface
npm run test:rust   # Rust
```

| Folder | What is in it |
| --- | --- |
| `src/` | The interface, in Vue 3 |
| `src-tauri/` | The app itself, in Rust with Tauri 2 |
| `android/home/` | The home app inside Android, in Java |
| `scripts/` | Preparing the engine, the home app and the installer |
| `docs/` | Architecture, measurements, compatibility and development |
| `tests/` | Tests of the interface |

[CHANGELOG.md](CHANGELOG.md) lists what has changed in each version.

## Roadmap

- Windows on ordinary computers: tried, measured, and with the features that only macOS has so far
- Several phones at once
- Key mapping for games
- Vulkan for all phones

There are no dates for these.

## Licences and credits

Copyright (C) 2026 Mphoola

ThabiPhone's own code is free software under the [GNU General Public License, version 3](LICENSE). You may use, study, change and share it. A version that you pass on must stay under the same licence, with its source. It comes with no warranty.

**These parts are not under that licence:**

- **Android and Google Play** come from Google and are not part of ThabiPhone. Google's terms: [Android SDK licence](https://developer.android.com/studio/terms) and [Google Play terms](https://play.google.com/about/play-terms/).
- **The engine** is a separate program: an own build of the Android Emulator, which contains QEMU under the GNU General Public License version 2 and parts under other licences. The recipe, patches and sources are in [thabiphone-engine](https://github.com/Mphoola/thabiphone-engine).
- **adb** is built from [android-tools](https://github.com/nmeum/android-tools), under the Apache License 2.0 and others.
- **The photos of Lake Malawi** have the Creative Commons licences below.

ThabiPhone's icon was drawn for ThabiPhone and has the same licence as its code.

ThabiPhone is built with [Tauri](https://tauri.app), [Vue](https://vuejs.org), [Rust](https://www.rust-lang.org) and many open-source packages. A built app lists them with their licences in Settings.

The photos come from Wikimedia Commons. ThabiPhone cropped them and made them smaller. The pictures on this page show Blue bay as the wallpaper, Sun through clouds while opening, and all eight in the wallpaper chooser.

| Photo | By | Licence |
| --- | --- | --- |
| [Rocky shore](https://commons.wikimedia.org/wiki/File:Cape_McLear,_Malawi_%282499273862%29.jpg) | Joachim Huber | [CC BY-SA 2.0](https://creativecommons.org/licenses/by-sa/2.0) |
| [Blue bay](https://commons.wikimedia.org/wiki/File:Cape_McLear,_Malawi_%282498435659%29.jpg) | Joachim Huber | [CC BY-SA 2.0](https://creativecommons.org/licenses/by-sa/2.0) |
| [Sun through clouds](https://commons.wikimedia.org/wiki/File:Dawn_on_the_lakeshore_%2815060934602%29.jpg) | Ludger Heide | [CC BY-SA 2.0](https://creativecommons.org/licenses/by-sa/2.0) |
| [Golden lake](https://commons.wikimedia.org/wiki/File:Dugout_on_Lake_Malawi_%2814874751077%29.jpg) | Ludger Heide | [CC BY-SA 2.0](https://creativecommons.org/licenses/by-sa/2.0) |
| [Nkhata Bay](https://commons.wikimedia.org/wiki/File:Flickr_-_ggallice_-_Lake_Malawi_sunset_%281%29.jpg) | Geoff Gallice | [CC BY 2.0](https://creativecommons.org/licenses/by/2.0) |
| [Cape McLear sunset](https://commons.wikimedia.org/wiki/File:Sunset_at_Cape_McLear,_Malawi_%282498458083%29.jpg) | Joachim Huber | [CC BY-SA 2.0](https://creativecommons.org/licenses/by-sa/2.0) |
| [Dugout canoes](https://commons.wikimedia.org/wiki/File:Dugout_canoes.jpg) | Collinsalex2 | [CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0) |
| [Evening rocks](https://commons.wikimedia.org/wiki/File:Lake_Malawi_%282490513524%29.jpg) | Joachim Huber | [CC BY-SA 2.0](https://creativecommons.org/licenses/by-sa/2.0) |

ThabiPhone is an independent project. It is not affiliated with, or endorsed by, Google. Android and Google Play are trademarks of Google LLC. All other names belong to their owners.
