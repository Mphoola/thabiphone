# Architecture

ThabiPhone is a Tauri 2 app. Vue 3 draws the interface and Rust does everything else. The interface never starts, stops or reads a process.

```text
Vue pages and components
        |
     stores/            what the interface currently knows
        |
services/backend.js     the only file that calls Rust
        |  Tauri commands
src-tauri/commands/     thin wrappers
        |
core::AppState          shared state
   |            |
config          engine::VirtualizationBackend
   |                    |
storage (SQLite)     engine/android_emulator
```

## Rust modules

| Module | Responsibility |
| --- | --- |
| `commands` | The functions the interface may call. No logic. |
| `core` | `AppState`, shared by all commands, and logging. |
| `config` | Settings and their validation. |
| `storage` | The SQLite connection and schema migrations. |
| `platform` | Facts about the host computer, with one file per operating system, and the picture of Android behind the page. |
| `device` | Device identity, the settings a device can have, and the allowed changes of run state. |
| `engine` | The `VirtualizationBackend` trait and its types. |
| `image` | Android images: reading, compatibility, the download list, download, verification and removal. Knows nothing about the engine. |
| `adb` | Talks to a running Android through adb: apps, ports and the internet check. Every command names its device. |
| `apk` | Reads name, version and requirements from an APK, without Android. |
| `bundle` | Opens what an app is installed from, an APK or an archive with several, and picks the parts that fit a phone. |
| `resources` | Measures a running device: memory, processor and storage. |
| `quit` | Saves Android or shuts it down before ThabiPhone quits. |
| `errors` | `EmulatorError`, the only error type that leaves the core. |

A module is added in the phase that first needs it.

## Commands

| Command | Input | Answer |
| --- | --- | --- |
| `get_platform_info` | none | System, chip, cores, memory and hypervisor |
| `get_settings` | none | `{ theme, startLastDevice, pauseWhenMinimized, continueAndroid, developerMode, ecoMode, sleepAfterMinutes }` |
| `get_notes` | none | `{ on, apps }`: whether notifications of Android show on the computer, and of which packages |
| `choose_notes` | `on`, `apps` | The same, once macOS and a running Android have agreed |
| `get_developer` | none | `{ state, name }`: whether the usual Android tools can use the phone. `developer-changed` says when to ask again |
| `update_settings` | All of these. `theme` is `system`, `light` or `dark`, `sleepAfterMinutes` is 0 (never), 5, 10 or 30 | The saved settings |
| `get_engine_status` | none | `state`: `notInstalled`, `noAcceleration` or `ready`, with the name and version if installed |
| `get_licences` | none | The licence texts that come with the engine: `[{ name, text }]` |
| `get_images` | none | `{ installed, available, selected }` |
| `download_image` | `id`, `licenseAccepted`, `progress` channel | The new image list, once installed |
| `cancel_image_download` | none | Nothing |
| `discard_image_download` | `id` | The image list, without what an unfinished download left |
| `get_usage` | `id` | What a running phone uses itself, what it takes from this computer, and its storage |
| `phone_seen` | `id`, `seen` | Nothing. Pauses or wakes Android, if the settings say so |
| `free_memory` | `id` | How many bytes became free inside Android |
| `select_image`, `remove_image` | `id` | The new image list |
| `get_devices` | none | `{ devices, choices, last }` |
| `create_first_phone` | none | The id of the phone that ThabiPhone brings along |
| `create_device` | `device`: the settings, `imageId` and `storageMb` | The new device list |
| `update_device` | `id`, `settings`: `name`, `memoryMb`, `cpuCores`, `resolution`, `frameRate`, `vulkan`, `camera`, `microphone` | The new device list |
| `delete_device` | `id` | The new device list |
| `start_device`, `restart_device` | `id` | The device list, while Android is still booting |
| `stop_device` | `id`, `force` | The device list, once Android has ended |
| `open_screen` | `id`, `width`, `height` | The number of the new stream. It replaces the one before |
| `next_frame` | `stream` | Raw bytes: RGBA pixels, then width, height and rotation. Empty when the stream has ended |
| `close_screen` | `stream` | Nothing |
| `send_input` | `id`, `inputs`: touches, keys and text | Nothing |
| `rotate_device` | `id`, `rotation` | Whether it was turned. An app that stays upright is left alone |
| `paste` | `id` | Nothing |
| `take_screenshot` | `id` | The path of the new file |
| `record_screen` | `id` | The path of the new film, once the recording has ended |
| `stop_recording` | | Nothing |
| `expects_lock` | `id` | Whether the phone had a code when it was used last. Answers without Android |
| `get_lock` | `id` | `"pin"`, `"password"` or `"pattern"` while Android waits for it, or `null` |
| `lock_device` | `id` | Locks Android. `false` if it has no code |
| `choose_code` | `id` | Opens Android's page for a new code |
| `is_working` | `id` | Whether sleep would interrupt sound, a download, a copy or a recording |
| `sleep_device` | `id` | Locks Android if it has a code, and pauses it until `phone_seen` |
| `close_phone` | | The same as the phone window's own button for closing |
| `open_lock` | `id` | Nothing. Brings Android to its own page for the code |
| `unlock` | `id`, `code`: `text` or `pattern` | Whether Android took the code, or how long it wants to wait |
| `set_photo` | `id`, `photo` | Nothing. The photo of Lake Malawi becomes the wallpaper |
| `open_shared_folder` | | Nothing. Switches the shared folder on and shows it |
| `is_fullscreen`, `set_fullscreen` | none, or `fullscreen` | The state, or nothing |
| `set_mini` | `mini`, `turned`, `desktop`, `shape`, `height` | Nothing. Makes the phone window small and keeps it above the others, or gives back its former size and place |
| `get_applications` | `id` | The installed apps, without those of Android itself |
| `choose_apk` | none | What the chosen file is, or `null` |
| `install_apk` | `id`, `progress` channel | The installed app |
| `send_files` | `id`, `progress` channel | `{ copied, failed }`, for the files dropped on this window |
| `open_application` | `id`, `package` | Nothing |
| `uninstall_application` | `id`, `package` | The new app list |
| `get_mac_apps` | none | The packages with a launcher among the Mac's apps, or `null` on other systems |
| `add_to_mac`, `remove_from_mac` | `package`, and `name` and `icon` to add | The same, afterwards |
| `take_app` | none | The app whose launcher was opened, once, or `null` |
| `get_connection` | `id` | adb's path and version, the device's name in adb, the internet state and the ports |
| `add_port`, `remove_port` | `id`, `port`: `direction`, `computer`, `android` | The new port list |
| `force_quit` | none | Nothing. ThabiPhone ends |

Rust sends three events. After `devices-changed`, the interface asks for the device list again. `quitting` and `quit-failed` tell it what happens while ThabiPhone waits for Android before it quits.

A failed command answers `{ code, message }`. The code is stable. The message is written for people. `services/backend.js` turns both into a `BackendError`.

## Settings and theme

SQLite is the only place settings are stored. Rust reads the theme before it creates the window and keeps the window hidden until the page has loaded, so it opens in the right colours. A change is saved first and shown only after Rust confirms it. If saving fails, the interface returns to the stored value and shows the error.

If the database cannot be opened, the window still appears and explains why.

## Database migrations

`storage::MIGRATIONS` is a list, and SQLite's `user_version` records how many entries have run. Each one runs in a transaction. A released entry is never edited. A database made by a newer ThabiPhone is refused, not changed.

## Android images

Images come from two places. ThabiPhone finds those in the installed Android SDK. It uses them where they are and never copies, changes or removes them. Those that ThabiPhone downloads are kept in its own `images` folder and listed in the database.

1. The download list in `image/catalog.rs` fixes the address, size and checksum of every file. Nothing else can be downloaded.
2. Rust refuses to download until the licence has been accepted.
3. An interrupted download continues where it stopped, if the server allows it.
4. The size and SHA-1 checksum must match. Google publishes no stronger checksum for these files, so the download also has to use HTTPS. A file that differs is deleted.
5. The archive is unpacked in a work folder. The image must describe itself as expected and have its required files. Only then is it moved into place and registered.

An image is unregistered before its files are deleted, so an interrupted removal never leaves a damaged image in use.

## The first phone

`core/first_phone.rs` decides what opens. If the last phone can start, it opens. A phone counts only if its Android is on this computer and the engine accepts it. If no phone counts, ThabiPhone creates one called "ThabiPhone" with the usual values and starts it. If that name is taken, it gets a number. The other phones are not changed and stay in the manager. In every other case the manager opens.

The image is the newest supported Android on this computer, and of those the lightest. Everything that can be missing is checked before anything is created. If something is missing, the phone window opens on `FirstPhonePage.vue`, which shows the reason. If only Android is missing, it offers the download, or only the installation if the file is already complete. Nothing is downloaded or installed without that click.

## Devices

A device is a row in the database and a folder in `devices`. The folder belongs to the engine, which keeps Android's disks and its log there. Rust decides which values this computer allows and checks them when a device is saved and again when it starts.

- `AppState` changes one device at a time. The first ThabiPhone that opens locks the `devices` folder. A second one can show the devices but not change or start them.
- Closing the last window and Quit in the menu lead to the same place, `quit.rs`. It holds the exit back until Android is saved or has shut down. Closing the phone while the manager is open also shuts Android down, but ThabiPhone stays. Quit in the Dock asks first and takes the same way (`platform/quitting_macos.rs`), because the window library would end the app at once and its window would stand still meanwhile. At logout macOS does end the app directly. Then the shutdown runs while the app is closing.
- If the person wants it, closing saves Android and the next start continues there. An app that is being installed or too little disk space means a normal shutdown, and so does a failed save. Stop and Restart always shut Android down. See [virtualization.md](virtualization.md).
- If the person wants it, Android is paused while its window is minimized. Another window in front of it changes nothing. Android stays awake while an app plays sound (`dumpsys audio`), while ThabiPhone installs or copies something, and in Developer mode. ThabiPhone then asks again every 15 seconds.
- A crash leaves Android running. At the next start, the engine finds such devices by their folder and shuts them down.

## Screen and input

### Windows

`windows.rs` owns two windows. The phone (`phone`) shows Android and a toolbar. The manager (`main`) has the devices, apps, images and settings. ThabiPhone opens the phone when it starts the last device, and the manager otherwise.

- The phone window keeps the 9:16 shape of Android's screen. After a resize the other side follows the one that was dragged, and when Android turns, the window turns too.
- "Mini window" makes the phone window small and keeps it above all others (`useMini.js`, `enter_mini` in `windows.rs`). The page takes its bar, toolbar and dock away, so only Android's picture is left, in the same layer and stream. The system's title bar stays, because it moves the window. The desktop inside Android keeps its size meanwhile.
- Each window has its own stores. Rust tells both with events when devices, apps or settings change.
- `dropping.rs` reads a file that is dropped on a window. Rust remembers it for that window only, so one window can never install what the other one shows. The person still has to agree.

### While nobody uses Android

`core/attention.rs` is one task that waits for a change: a window of ThabiPhone comes to the front or leaves it, a device starts, a setting changes, or an app begins or ends to play. Without a change it only wakes up once, when the time for the pause has come. Input only writes down the time.

- **Eco mode.** Two seconds after another app has come to the front, `platform::use_economical_cores` moves the engine to the computer's economical cores (`PRIO_DARWIN_BG`). Android itself knows nothing of it. Coming back undoes it at once, and so do sound, an installation, developer mode and closing ThabiPhone.
- **Sleep.** After the chosen time without input the engine is paused, as for a minimized window. `is_working` in `adb/busy.rs` asks first: sound, any lock that an app holds to stay awake (calls, videos, copies), and the network traffic of three seconds. What cannot be read counts as work, and then it asks again after a minute. The page keeps the last picture, and the first movement of the pointer wakes Android.
- The home app writes an event when the first app begins to play and when the last one ends. An upright phone has no home app, so there it is only asked when ThabiPhone leaves the front.
- **The computer's screen** stays on for a video. `core/awake.rs` asks Android every 45 seconds, but only while ThabiPhone is in front and nobody has touched it for that long. An app that wants the screen on makes Android's window manager hold a `SCREEN_BRIGHT_WAKE_LOCK`, which `dumpsys power` lists (read in the source of Android 14). The setting that lets a phone never turn its screen off is no lock, so it does not count. `platform/awake.rs` then holds a power assertion of macOS (`PreventUserIdleDisplaySleep`), which `pmset -g assertions` shows. On Windows nothing asks yet.
- **Free memory** ends the apps that Android keeps only for a faster return (`am kill-all`). The computer gets nothing back: the engine never returns memory of the phone before it ends. A balloon device in the engine did not change that (tried on 25 December 2026: 730 MB taken from Android, the engine's `footprint` stayed at 2.2 GB).

### Camera and microphone

Two switches of a device, both off. Without them the engine gets the same definition and arguments as before.

- The camera is the computer's first one (`webcam0`). The definition names it for the back and the front, but the engine gives a camera away only once, so Android sees one, at the back. Many apps do not start their camera without one there. Until the person has answered macOS, the picture stays empty and nothing waits for it.
- The microphone needs `hw.audioInput=yes` and the engine's option `-allow-host-audio`. Without the option Android hears silence. The console's `avd hostmicon` does the same, but only once the engine runs.
- Both are part of the definition that a saved state must fit (`conditions` in `snapshot.rs`). After a change Android therefore starts from the beginning once.
- macOS asks the person when an app first uses one. It asks for ThabiPhone, because ThabiPhone started the engine. The texts are in `Info.plist`.
- `CaptureSign.vue` says that Android can use them, not that an app does. macOS itself shows that.

### A lost home app

Android writes a new app to its disk some time after it has installed it. If the engine ends hard before that, Android knows the app but has nothing of it any more. `prepare_desktop` therefore lets Android write everything (`sync`) before it notes the home app as done. If the home app is missing anyway, `launchables` notices it when the list cannot be read, and makes the desktop again, once. A normal start asks nothing more than before.

### Notifications

Off until the person switches them on in Settings, and then for the apps that they choose. `core/notes.rs` puts it together.

- `Notes.java` in the home app is Android's listener. ThabiPhone allows it through adb when the switch goes on and refuses it when it goes off, or at the next start of a phone that did not run. The file `notes` beside the phone's data remembers what Android knows. While the switch is off, Android does not run the listener, and ThabiPhone does not load Apple's framework.
- The listener takes only the chosen apps, and nothing that is ongoing, a group's summary, media or progress. It writes an event that says no more than "new", because others can read Android's log. ThabiPhone follows that log anyway (`adb/closing.rs`) and then reads the notifications once from the home app, which forgets them. They go through a pipe, never through a file, a log or a command.
- `shown` in `adb/notes.rs` decides what may be seen. Secret ones are left out. Private ones and everything that looks like a one-time code show only "New notification". Android takes a notification for private if its app says nothing about it, which is so for most.
- `platform/notes_macos.rs` shows them, without a sound because Android plays its own. macOS shows none while ThabiPhone is in front. macOS itself keeps what it has shown in its Notification Center until the person or the switch removes it. A click brings the phone forward and opens the app.
- While an app is chosen, a desktop is not paused, neither after a time nor with its window minimized. Eco mode stays.

### The screen

`ScreenPage.vue` uses the whole window. `useFrames.js` shows the picture, `useInput.js` sends input and `usePhoneShape.js` keeps the shape of the window.

- On macOS the picture lies behind the page and never enters it. `platform/picture_macos.rs` copies each frame into shared graphics memory and gives it to a layer below the web view. The page is see-through where its canvas is, so everything else of the page, the mouse and the keyboard work as before. The page only learns the rotation, and whether the picture is black or of one colour.
- The layer holds on to the visible part of the page with macOS's layout rules, because the title bar comes and goes in full screen without a word to the page.
- Where this is not possible, the page draws the frames on its canvas. That is so on Windows for now, and on macOS after an error, which is logged.
- While there is no picture, `SplashScreen.vue` fills the window, also behind the toolbar. It fades out over the first real picture. It shows one photo of Lake Malawi for the way in and another for the way out, with the name and a loader in the middle. Only a start of more than 12 seconds says more. The window has the photo's dark tone as its own ground, because it is seen for one frame before the page draws.
- The next frame is only read after the last one was drawn. The engine holds at most one frame back and skips the rest.
- A new size, a rotation or a hidden window ends the stream. Closing it in Rust also ends requests that still wait.
- Input goes out one request at a time, which keeps it in order. Movements that happen meanwhile are reduced to the last position.
- Touches are positions from 0 to 1 on the picture, together with its rotation. Rust turns them into pixels of the device.
- The wheel moves a finger, because that is how Android scrolls.

### The desktop

A device of the shape "desktop" is 1600 pixels wide with a density of 200. Its height follows the Mac's screen: what a window in full screen leaves below the bar and the camera, in steps of 8 pixels. On a MacBook Air of 2560 x 1664 that is 960. It is read once when ThabiPhone opens. When it changes, such as with another screen, Android starts fully once, and apps and files stay. Android itself draws and moves the windows of its apps ("freeform windows"). ThabiPhone draws what lies around them.

- `core/desktop.rs` prepares a device when its Android runs and its shape has changed. For a desktop it installs the home app, turns on windows and starts Android once more, because Android reads that setting only then. For a phone it takes both away again. A file in the device's folder remembers which home app is installed, so any other start only reads that file. Apps, accounts and files stay.
- A new phone is a desktop if its Android can be one, and an upright phone otherwise. A phone that exists keeps its shape until its settings change.
- The home app (`android/home`) shows the wallpaper and the icons. It draws once and then stands still. Its permissions are to set the wallpaper and to read pictures, which Android asks for before it hands out the wallpaper. ThabiPhone grants the second one through adb. Its list of apps, with their icons for the dock, can only be read by Android's own shell. `npm run home` builds it with the tools of the Android SDK, without Gradle. Its key is in `~/.thabiphone`, outside of git. With another key, Android refuses the new home app until the old one is removed.
- The wallpaper is Android's own, so everything in Android that sets one works. The lake lies over it until the person chooses something else, which `Wallpaper.java` sees from the number that Android gives every wallpaper. `WallpaperPanel.vue` offers the lake in five ways, a picture from the Mac and Android's own choice. It opens from the app drawer. It also has eight photos of Lake Malawi. `src/services/photos.js` names them, with their licences. The small ones are in the window's own files and are only read while the panel is open. The large ones are separate files in `src-tauri/photos`, which only go to Android when somebody chooses one.
- `usePower.js` has the four items of the power button, and `PowerCover.vue` shows its questions and the dark while Android sleeps. Unlike the pause of an unused phone, this sleep ends only with a click or a key. `AppState::come_back` leaves it alone when the window gets the focus.
- `LockPage.vue` stands in for Android's own page for the PIN, password or pattern of a desktop. The code goes to Android as key presses or touches and nowhere else, and only Android decides. `adb/lock.rs` reads from Android's own reports whether it is still locked, which code it wants and whether it waits. Android takes the space key on that page for "back", so the home app's keyboard (`Keys.java`) puts the space in. `expects_lock` tells from the last time that a code will be wanted, so that the desktop does not show first.
- The start and closing screens do not depend on the wallpaper. No bar shows until the desktop does (`covered` in `useLock.js`). The bar keeps its place meanwhile, so that nothing jumps. The recent apps and the unlock page lie on the phone's own wallpaper (`WallpaperScene.vue`), also before Android runs. The home app writes a line into Android's log of events when it shows another one. `adb/closing.rs` reads that log anyway, and then the name of the lake's light or a copy of the picture goes into the device's folder. A wallpaper that moves has no copy, so the lake stands in for it.
- Without any Android, the first screen (`FirstDownload.vue`) offers the one with the Play Store first and the smaller one second. The space it asks for is the rest of the download, the unpacked image and a full phone.
- `DesktopShell.vue` puts the bar above the picture and the dock and the app drawer on top of it. `useDesktop.js` knows the apps and windows. It reads the windows after a tap, an action or a closed app, never at intervals.
- Android draws the windows, and ThabiPhone corrects what it does with them (`adb/windows.rs`, `useWindows.js`):
  - Its button for the whole screen gives an app that stays upright black strips. Such an app becomes a window as large as the screen instead. Any other app gets Android's real whole screen, where a film can hide everything else.
  - An app on the whole screen has no title bar, so ThabiPhone's bar shows its name and its buttons. The size from before is remembered on the computer.
  - When such an app becomes a window again, Android 14 draws it in the corner of an otherwise white screen until its window gets another size. So it gets one that is 2 pixels lower first.
  - ThabiPhone's mouse is a finger for Android, which has handles at the corners only then. `useWindowEdges.js` takes the pointer at every edge before Android sees it, draws the new outline, and tells Android the size once at the end.
  - Its title bars always have an arrow for Back. On an app's first page, `useArrows.js` takes the clicks there and Rust paints the arrow over with the colour of the bar, in the picture itself (`Covered` in `picture_macos.rs`). `leaves` in `adb/windows.rs` knows the first page from the number of open pages and from Android's log of who answers Back. An app that was made for an older Android answers every Back itself. It counts as on its first page until somebody uses it, and again after Back has found nothing. Where the page draws the picture, the arrow stays.
- While an app fills the screen, the dock leaves and comes back with the pointer at the lower edge (`useTuckedDock.js`).
- `RecentApps.vue` replaces Android's own screen for the recent apps, which paints over the wallpaper and cuts windows off. The pictures on its cards are cut out of one picture of the screen, taken when the person leaves an app through ThabiPhone or opens the recent apps. A window that was always covered shows its icon. Android's own screen still opens with a swipe up from the line at the lower edge.
- The person decides which apps are on the desktop and in the dock, in the menu of an app (`AppMenu.vue`): right button in the dock and in the drawer, right button or a long press on an icon of the desktop. A drag in the dock, or "Move left" and "Move right" in the menu, changes the order there. The home app remembers both lists in the phone (`Kept.java`) and tells them with the list of apps, so they survive a restart and belong to that phone only. A new app adds itself nowhere. Open apps are in the dock as long as they are open.
- On Android's picture, the right button holds a finger there, because Android opens its menus with that.
- The bar shows the time and the network, and holds the tools (`DesktopStatus.vue`). Android's own signs for them are hidden on a desktop and come back with the upright shape; its messages stay. The home app writes an event when a connection comes or goes. The empty strip above Android's apps cannot be removed without root.
- The dock is glass. The page cannot blur the picture behind it, which lies outside of the page, so macOS does (`platform/glass_macos.rs`), and CSS where the picture is a part of the page (`useGlass.js`).
- The home app opens every new window (`Opening.java`), because only an app can tell Android the size before the other app starts. An app that only knows upright gets the shape of a phone. ThabiPhone made windows larger after the start before, and Facebook Lite, which looks at its size once, left the rest empty.
- After a window has changed its size, `useFitting.js` looks once whether an upright app has left its right side empty, or exactly the height that its window gained. Android then builds the app again: `refresh_window` minimizes it, ends its process as Android does for memory, and opens it in the same place, so the app gets its saved state back. While a text field waits for keys or sound plays, or if the process goes on, a button offers it instead.
- Android puts an app away when Back finds nothing in it to go back to. It tells nobody before, so `useBack.js` opens the app again as soon as Android reports it. Only after a Back from ThabiPhone, and not for an app that ends itself.
- Android's own screen has the shape of the computer's. In a flatter window, `shape_desktop` makes the desktop less high (`wm size`). Android then leaves strips above and below, which `Frame::keep_middle` skips without copying, and `send_input` moves the touches. The file `height` beside the phone's data remembers it, because Android does too.
- Android's keyboard on the screen is off unless the file `keyboard` is there. `Keys.java` takes its place on a desktop: it shows nothing, while Google's keyboard leaves a black strip. `keyboard-done` tells what Android knows already.
- A newer home app is only installed again. The start that turns a phone into a desktop is not repeated. Android ends the old home app for that and shows Google's home screen, so ThabiPhone presses Home afterwards.
- The bar stays in full screen and holds the way out. The picture lies below it. A Mac's screen is higher than the desktop's shape, so this takes nothing from the picture there. The dock is the same as in the window.
- The bar shows the phone's own CPU and RAM. `resources/gauge.rs` is the only place that measures, so the bar and the Devices page tell the same reading. `adb/vitals.rs` keeps one shell open and reads `/proc/stat` and `/proc/meminfo` with it, without a new process: CPU is the busy share of the phone's cores since the last reading, RAM is what is not available to apps. `resources/load.rs` measures the engine, ThabiPhone and its window on the computer, where 100 % is one core. Nothing is read while nobody can see it.
- The X of a window only takes the window away in Android 14: the app stays among the recent ones and keeps running. `adb/closing.rs` follows Android's own log of events and then removes the app as if it had been swiped away. Its timers and messages still come. Back and minimizing keep an app.
- Only Android 14 was seen to give these windows title bars. Android 17 leaves them out, so the desktop is not offered for it.

## Apps

An engine that offers adb tells the core how to reach a device. Everything after that is the same for all engines.

- Rust opens the file dialog and remembers the chosen file. The interface cannot name another file to install. If the file changed since it was shown, it is refused.
- An archive is unpacked into a temporary folder that only this user can open, and which is deleted right after reading or installing. Names in the archive never become names on this computer, no more is written than the archive announced, and there must be space for it. Its parts go into one session of Android's package manager, so the whole app is installed or nothing. Android itself checks the signatures.
- Other files go into the phone's Download folder. An existing file is never replaced: the new one gets a number. A file that arrived only in part is removed.
- The file is sent straight into Android's package manager, so progress is the number of bytes that were really sent. Installing afterwards has no measurable progress.
- Android has no command that lists the names of apps. ThabiPhone reads the manifest and the resources from each installed file and remembers them until the app changes.
- Android decides which screen opens when an app starts.
- Package names are checked against Android's own rule before they become part of a command.
- "Add to Mac" makes a small app in `~/Applications/ThabiPhone Apps` (`launchers.rs`). Its program is a script that opens `thabiphone://open/<package>` with ThabiPhone and ends. macOS starts ThabiPhone for that address or hands it to the one that runs, which arguments of `open` would not reach. Rust checks the package and keeps the wish, and `useLaunched.js` takes it once the phone is ready and unlocked. Any app or web page can send such an address too, but it can only open an app that is in the phone. Only an app with the key `ThabiPhonePackage` in its `Info.plist` is ever removed.
- Ports are connected with adb and end with the device. An existing connection is never replaced.

`icon/` finds an app's icon in the APK. Android draws most icons from instructions in XML, so they are turned into an SVG that holds only numbers, colours and path letters. If an icon uses something unknown, such as a colour from Android's theme, the app's bitmap is used, or else the interface shows the first letter of the name.

The `history` table keeps what was installed on a device and removed from it through ThabiPhone. It is deleted together with the device.

## Replaceable engine

`AppState` holds an `Option<Arc<dyn VirtualizationBackend>>`, which is `None` when the engine is missing. `engine` in `lib.rs` is the only place that names one. A backend reports its capabilities at runtime. If it has no hardware acceleration, its status is `noAcceleration` and never `ready`, because ThabiPhone does not fall back to software processor emulation.

`android_emulator/locate.rs` chooses the engine, adb and the borrowed images. The engine packed with ThabiPhone comes first, then the one that `npm run engine` prepared. A missing engine is an error, and an installed Android SDK never takes its place. Only its images are used. `THABIPHONE_SDK` can choose another emulator, in debug builds only.

`android_emulator` is the first backend. It starts, watches and stops one device at a time and reads frames from it. See [virtualization.md](virtualization.md).

### adb

adb works through a server in the background. `android_emulator/server.rs` gives ThabiPhone its own one on port 15037, so the usual server on port 5037 is never used or stopped.

- The server only knows devices that the engine or ThabiPhone names. It ignores phones on USB and in the network.
- ThabiPhone's devices use console ports from 5586. Other adb servers look for emulators up to 5585, so they do not find them.
- adb's key and the engine's settings are in the `engine` folder of ThabiPhone's data, not in `~/.android`. adb knows no variable for this, so only its server gets another `HOME`. The engine gets `ANDROID_EMULATOR_HOME`.
- The server ends when ThabiPhone quits, unless it still has a running Android. After a crash or Ctrl+C it stays, and the next ThabiPhone uses it again.

The variables are set for the whole process, before any other thread exists, so every command that ThabiPhone starts agrees on the server.

### Developer mode

A switch in the settings, off by default. While it is on, `core/developer.rs` looks every two seconds whether the running phone is there for the usual Android tools, and `adb/tools.rs` asks their adb server on port 5037 to connect to `127.0.0.1:5587`. That is what `adb connect` does. The tools then work without any variable.

- ThabiPhone only asks that server to connect and disconnect. It never stops it. If none runs, it starts the SDK's own adb, but only when the person already has a key, so nothing is written into `~/.android`.
- Both servers use the phone at the same time. ThabiPhone keeps its own.
- Android asks on its screen before it accepts the computer's key. ThabiPhone does not answer for the person.
- Port 8081 is connected for Metro, also after a restart and a quick start.
- Turning the mode off, stopping the phone or quitting ThabiPhone takes the phone away from the tools. Android remembers the allowed key.

## Platform boundary

Code for one operating system belongs in `platform/macos.rs` or `platform/windows.rs`. The core builds for other systems so that tests can run there, but they are not supported.

## Installer

`npm run home` has to run once before, for the desktop's home app. `npm run installer` checks and prepares the engine, then builds the app with `tauri.installer.json` on top of the usual configuration. Only that file packs `src-tauri/engine` and `src-tauri/home.apk` into the app, because Tauri refuses to build when a packed folder is missing. `tauri dev`, the tests and a normal build therefore work without the engine folder.

- The app and all programs in it have ad-hoc signatures. ThabiPhone itself has a hardened runtime, and `Entitlements.plist` gives it only the camera and the microphone, for which macOS still asks the person. The engine's programs keep the ones they were built with, of which only the hypervisor is needed for certain.
- `codesign --verify --strict` complains about `emulator/emulator` on its own, because it takes the folder of the same name for an app. The signature is valid, also as part of the whole app.
- The paths of the computer that builds it are left out of the program.

## Security

The window has a content security policy that blocks remote content. It can call the commands above and listen to events, and nothing else.
