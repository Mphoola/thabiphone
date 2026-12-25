# Performance

Every measurement of ThabiPhone since the first day, oldest first, with its method. The newest version is at the end. All of them come from one computer, so take them as readings and not as promises.

## Test computer

MacBook Air M2, 8 GB of memory.

## Planned measurements

| Measurement | Phase | Result |
| --- | --- | --- |
| Engine memory and processor use | 2 | First readings below. Settled idle not measured |
| Cold boot | 2 | First readings below, until `boot_completed` |
| Frame delivery | 5 | Measured until ThabiPhone's own code, not until the window |
| Full baseline and method | 8 | See Phase 8 below |
| Quick boot and snapshot restore | 9 | Not measured |

Each result will record the macOS version, engine version, Android image, device settings and number of runs. Host memory use and memory assigned to Android are always reported separately.

## First readings, 22 December 2026

macOS 26.7.3, emulator 36.6.11, `android-34/google_apis/arm64-v8a`, 2 cores, 2048 MB requested and 2560 MB given, 720 x 1280, no window. Run by hand, one run each, with other apps open.

| | First boot | Second boot |
| --- | --- | --- |
| Launch until `boot_completed` | 38.6 s | 16.3 s |
| Shutdown | 1.7 s | 2.4 s |
| Engine memory, `footprint` total | 2503 MB | 2322 MB |
| Engine processor use, 120 to 180 s after boot | 68.8% of one core | Not measured |

- Both boots were cold. The first also created the data partition and ran Android's first setup.
- Boot times have an error of about 1 second, the pause between checks.
- The processor reading may include first-run work, so it is not an idle figure. The `netsimd` helper used another 14.6% of one core.
- `phys_footprint` showed about twice the memory (5066 and 4870 MB). It may count guest memory twice, which is not confirmed.
- macOS reported memory pressure warnings during both runs, never critical.

Shutdown in this table closed the emulator without telling Android, which can lose data. ThabiPhone does not use it any more.

## Second readings, 23 December 2026

Same Mac, emulator, image and screen size.

| Memory for Android | Emulator memory on the Mac | Home screen appeared |
| --- | --- | --- |
| 2560 MB | 2235 MB | Yes |
| 2048 MB with `-lowram` | 2000 MB | Yes |
| 1536 MB with `-lowram` | 1642 MB | Yes |

Memory is the `footprint` total. The first row was read 5 minutes after boot, the others about 45 seconds after the home screen, so the rows are not a strict comparison. `phys_footprint` again showed about twice as much.

| Settled idle, 60 s, 5 minutes after boot, 2560 MB | Screen on | Screen off |
| --- | --- | --- |
| Emulator, share of one core | 12.9% | 12.7% |
| `netsimd`, share of one core | 1.6% | 4.5% |

Through ThabiPhone (`npm run test:boot`, one run): first boot 31.4 s, second boot 15.2 s, clean shutdown 18.6 s, and 354 frames of 720 x 1280 received in 10 s while swiping. This is delivery to Rust, not to a window.

The same test with 2048 MB and `-lowram` (one run): first boot 32.9 s, second boot 16.9 s, clean shutdown 26.3 s, peak emulator memory 2068 MB, and 246 frames in 10 s. Memory was sampled every 2 seconds during this run, which may have slowed it.

## Phase 4, 23 December 2026

`npm run test:boot` on the same Mac, one run, 2 GB, 2 cores, 720p and a frame rate of 30. The user started another device about 30 seconds before the end, so the last values may be a little high.

| Step | Seconds |
| --- | --- |
| First boot | 33.3 and 32.4 |
| Later boots | 15.7, 19.2, 15.7 and 16.4 |
| Shutdown | 20.8 |
| Shutdown while paused | 16.3 |
| Shutdown while starting | 25.7 |

ThabiPhone received 120 frames in 10 seconds of swiping. With the earlier default of 60, it received 354. Phase 5 found the cause: the test paused between its swipes, so Android had nothing new to draw.

## Phase 5, 23 December 2026

The same Mac and image, 2 GB, 2 cores and 720p, with a development build and other apps open. A finger drags a list for 8 seconds without a pause (`npm run test:boot`). The values end in ThabiPhone's own code; drawing in the window is not included.

| | Frame rate 30 | Frame rate 60 |
| --- | --- | --- |
| Runs of the final test | 1 | 1 |
| Frames per second that arrived | 22.6 | 43.9 |
| Of them, different from the one before | 22.2 | 43.6 |
| Counted by the emulator | 35.8 | 64.5 |
| Touch until the next picture, median of 10 | 37 ms | 17 ms |
| Touch until the next picture, slowest of 10 | 107 ms | 32 ms |

- Five earlier runs of the unfinished test gave 26.4 to 28.9 frames per second at 30, and one gave 44.1 at 60. The reason for the lower last value at 30 is not known.
- The emulator counts more frames than the setting allows. The reason is not known.
- While frames were sent, the emulator used 117 to 144% of one core. These are a few samples, not an average.
- Boots in this run: first 33.8 and 30.5 s, later 15.6 to 16.4 s. Shutdown 17.3 s, while paused 10.2 s, while starting 18.5 s.

## Phase 6, 23 December 2026

`npm run test:apps` on the same Mac and image, 2 GB, 2 cores and 720p, with a development build and other apps open. The app is Fossify Calculator, about 7 MB. The two runs that passed, in seconds:

| Step | Run 3 | Run 4 |
| --- | --- | --- |
| Install 1.3.0 | 7.5 | 4.5 |
| Open, until its buttons are found | 5.2 | 6.1 |
| Replace with 1.4.0 | 3.8 | 5.8 |
| Install 1.4.0 again after uninstalling | 2.3 | 3.5 |

- In run 2, the first install took 16.8 s while the code check (`npm run lint:rust`) ran at the same time.

## Phase 8, 23 December 2026

### Method

`npm run bench` boots a temporary device of its own with 2 GB, 2 cores, 720p and a frame rate of 30, and prints every value. Close heavy apps first, connect the charger and turn Low Power Mode off, because all of them change the results.

- **Boot** ends when Android reports that it has finished.
- **Idle** is the engine with the helpers it started, over 60 seconds, beginning six minutes after the boot.
- **Memory** is the `footprint` total on macOS, which the resource monitor shows as well. The resident size is not used, because it falls when macOS compresses or swaps memory: it changed from 1,103 to 524 MB within a minute while the footprint stayed at 2,033 MB. `phys_footprint` was exactly 2 GiB minus 16 KB higher, so it very likely counts Android's memory twice.
- **App launch** is `TotalTime` from `am start -W` after the app was stopped.

### Baseline

MacBook Air M2, 8 GB, macOS 26.7.3, emulator 36.6.11, `android-34/google_apis/arm64-v8a`. One run, on mains power, with VS Code open. macOS's photo analysis used about half a core at the start.

| | Result |
| --- | --- |
| First boot | 25.0 s |
| Later boots | 14.8, 18.8 and 18.8 s |
| Shutdown | 15.1, 10.8, 7.7 and 6.4 s |
| Calculator launch, 5 times | 0.17 to 0.31 s, median 0.19 s |
| Calculator installed again (7 MB), 3 times | 0.5 to 0.7 s |
| Engine memory on the Mac | 2,033 MB |
| Memory used inside Android | about 1,260 of 2,074 MB |
| Storage of the device | 1,291 MB |

### What Android does while it is idle

Share of one core over 60 seconds, one run each.

| | After boot | Engine | `netsimd` | Together |
| --- | --- | --- | --- | --- |
| With sound | 3 min | 37.6% | 12.5% | 50.2% |
| With sound | 6 min | 20.6% | 4.1% | 24.8% |
| Then Bluetooth off | 7.6 min | 17.8% | 3.6% | 21.4% |
| Then Wi-Fi scanning off too | 9.1 min | 18.6% | 3.7% | 22.3% |
| Without sound | 3 min | 44.3% | 15.0% | 59.3% |
| Without sound | 6 min | 25.5% | 5.3% | 30.8% |

- Android settles by itself during the first six minutes. Its busiest app at 3 minutes was the Google search app.
- Sound does not make the engine busier. macOS's sound service used 12 to 14% of a core in most readings with sound and less than 5% without. The link is not proven.
- Turning Bluetooth and Wi-Fi scanning off makes little or no difference, so ThabiPhone leaves them as Android has them.
- Differences of a few per cent mean little with one run each. Spotlight was busy during part of the test with sound.

### Drawing compared

A test window drew changing 720 x 1280 pictures for 15 seconds, on battery with Low Power Mode on. Processor time of the page and of macOS's graphics process together, in per cent of one core:

| | Pictures per second | Processor |
| --- | --- | --- |
| Canvas 2D, round 1 | 16.8 | 12.1%, not comparable because of the lower rate |
| WebGL, round 1 | 27.8 | 15.7% |
| WebGL, round 2 | 27.8 | 17.1% |
| Canvas 2D, round 2 | 27.8 | 19.1% |

There is only one valid run of canvas 2D. The difference is small, so ThabiPhone keeps canvas 2D.

## Phase 9, 23 December 2026

Temporary devices with `android-34/google_apis/arm64-v8a`, 2 cores, 720p and a frame rate of 30, on battery with Low Power Mode on, with 3.0 to 3.2 GB of swap in use at the start.

### By hand, one run each

| | 2048 MB | 1536 MB |
| --- | --- | --- |
| Boot | 30.7 s | 28.6 s |
| Save | 4.6 s | 2.5 s |
| Close after saving | 1.8 s | 2.3 s |
| Continue, until adb answers | 7.7 s | 6.3 s |
| `ram.bin`, the largest file | 945 MB | 765 MB |

- The smaller device was saved about 30 seconds after its boot, the larger one after 60 seconds.
- A file that was written after saving was gone when the same state was loaded a second time. ThabiPhone therefore uses a state only once.
- With half of `ram.bin` cut off, the emulator crashed in both tries and did not boot.

### `npm run test:saved`, 2048 MB

| | Run 1 | Run 2 | Run 3 |
| --- | --- | --- | --- |
| First boot | 32.0 s | 34.0 s | 29.5 s |
| Save and close | 7.8 s | 8.4 s | 6.3 s |
| Size of the state | 868 MB | 889 MB | 851 MB |
| Continue after one minute | 6.3 s | 7.1 s | 6.3 s |
| Clock right after | | 3.6 s | 1.1 s |
| Boot after a normal shutdown | | 16.8 s | 15.4 s |
| Save while paused, and close | | 7.6 s | 9.2 s |
| Start with a damaged state | | 15.8 s | 16.8 s |
| Save and close again | | 5.7 s | 5.6 s |
| Start with one core instead of two | | 18.3 s | 18.0 s |

- Run 1 failed after continuing, because adb was not ready yet. ThabiPhone now waits for it, so the values of runs 2 and 3 include that wait.
- Runs 2 and 3 damaged the state in different ways without changing its size. Both times the emulator noticed it and booted by itself.

## Start, memory and full screen, 24 December 2026

Temporary devices, our engine 35.3.8, 720p, a frame rate of 30, one run each, with other apps open and 3.8 to 4.9 GB of swap in use. Memory is the `footprint` total of the engine.

### The engine's own check before a start

Measured on fresh copies of the engine, which macOS has to load and check again. The delay is expected after a new installation and probably after a restart of the Mac.

| | First time | Later |
| --- | --- | --- |
| `emulator -accel-check`, as before every start until now | 8.1 s | 0.04 s |
| Starting the engine without it (`emulator -version`) | 2.5 s | 0.01 s |

ThabiPhone now asks macOS (`kern.hv_support`), which takes a few milliseconds. The engine still gets `-accel on` and refuses to start without a hypervisor. ThabiPhone also asks every 0.2 s instead of 0.5 s whether Android has booted.

### Android 17 with the Play Store, 2 cores

| | 3072 MB | 4096 MB |
| --- | --- | --- |
| First boot | 16.5 s | 16.7 s |
| Engine memory, home screen, 30 s after the start | 2958 MB | 3397 MB |
| Engine memory with a YouTube video, sideways | 3195 MB | 3631 MB |
| Pictures per second at 1280 x 720 | 29.2 | 30.0 |

With 3072 MB and 4 cores, in another run: saved in 7.2 s, continued in 3.2 s, and the state took 1.3 GB on the disk.

Android 14 with 2048 MB: first boot 20.5 s, 2317 MB after about two minutes of use.

### The built app

A release build with a temporary identity and data folder, on a locked Mac, Android 17 with 3072 MB. First start: 2.4 s until the engine started, then 17.4 s until Android had booted. Second start, without a saved state: 0.7 s, then 5.7 s. ThabiPhone itself used 21 MB and its web view 25 MB, without a picture, because a locked Mac hides the window.

### No gain

- `netsimd` uses 5 MB, so it stays.
- Android 17's kernel can return unused memory, but our engine has no sign of supporting it.

## Android 14 with the Play Store, 24 December 2026

`google_apis_playstore`, revision 14, 2048 MB, 2 cores, 720p, on battery with Low Power Mode on and a browser open. One run each. The video is Big Buck Bunny on YouTube's website in Chrome 113, sideways at 1280 x 720, because the image's YouTube app asks for an update first.

| | Result |
| --- | --- |
| First boot | 27.7 to 28.5 s |
| Later boots | 13.6 and 16.1 s |
| Save, continue | 7.3 s, 3.4 s |
| Engine memory, home screen, 30 s after the first start | 2112 MB |
| Engine memory with the video | 2164 to 2486 MB when settled, up to 2638 MB after the first start |
| Pictures per second, first minutes after the first start | 0.2 to 7 |
| Pictures per second, second start, one minute later | 22.8 to 28.6 |

- With 3072 MB, shortly after the first start: 6.8 pictures per second and 3262 MB, so more memory did not help.
- Android 17 with 3072 MB under the same conditions, right after its first start, in the YouTube app: 21.6 pictures per second, 2803 MB on the home screen and 3087 MB with the video.
- Android ended only cached background processes to free memory, never the Play Store or the system. Its status bar crashed once while booting, because of the simulated SIM card, and came back.

## The engine's lost processor core, 24 December 2026

With Android idle on the home screen, the engine still used one whole core of the computer. A sample of the process showed one thread that never left `MVKDeviceMemory::~MVKDeviceMemory` in the engine's MoltenVK 1.2.11. gfxstream calls it while it cleans up after an app that used Vulkan and has ended, such as Chrome's graphics process. The thread went on until the device stopped, and the engine then had to be ended by force.

ThabiPhone now starts the engine with `-feature -Vulkan`. Apps use OpenGL ES instead. A device can allow Vulkan again under "Vulkan graphics for some games". This setting is part of what a saved state must fit, so a change makes Android boot.

Android 14 with the Play Store, 2048 MB, 2 cores, 720p at 30 pictures per second, on battery without Low Power Mode. Percent of one core, 9 seconds each, in the app's real window. The video is Big Buck Bunny on YouTube's website in Chrome 113.

| | Before | After |
| --- | --- | --- |
| Engine, video | 133 to 138 | 60 to 61 |
| Engine, home screen after Chrome has ended | 100 to 102 (without the window) | 7 to 8 |
| Engine, scrolling in Settings | 53 | 55 |
| App, web view and its graphics together, video | 21 to 24 | 26 |
| Pictures per second, video | 27 to 30 | 30 |
| Engine memory with the video | 2472 to 2535 MB | 2237 MB |
| Crashes of Chrome's graphics process | 6 | 0 |
| Engine's end | by force, after more than 20 s | by itself, after about 5 s |

The full screen shows the video at 30 pictures per second with 57 percent for the engine. A touch showed on the screen after 70 ms (median of 12, measured before the change).

Android 17 works without Vulkan. The fault was not seen there, but Chrome only came as far as its first page in that test. No game was tested.

**A repair in the engine** would allow Vulkan for all devices again. MoltenVK has since rewritten this destructor: it no longer lets every bound image remove itself, but only clears their pointers under a lock (`MVKDeviceMemory.mm` on its main branch, not in 1.4.0). The engine would have to be built with such a version, and tested again. Whether this ends the fault is not proven.

### Tried without a gain

- **4 cores instead of 2:** Settings opened in 0.25 to 0.28 s with both, once Android had settled, and no faster under load. A first run that seemed faster was chance. 3 cores are not offered and were not tested.
- **Pictures through shared memory** (the engine's MMAP transport): the reader used 1.7 instead of 4.0 percent of a core and the engine as much as before. A picture could also be torn. Not kept.
- **Another drawing method in the window:** drawing takes 1 ms per picture. The whole way of the picture through the app costs about a quarter of a core, so a native layer was tried later and kept, see [below](#the-picture-behind-the-page-24-december-2026).
- **Decoding VP9 in hardware:** the engine decodes H.264 with VideoToolbox but VP9 in software. The same video at 720p and 60 pictures per second cost 142 percent as VP9 and 132 as H.264. The M2 can decode VP9 after `VTRegisterSupplementalVideoDecoderIfAvailable`, but the engine would have to be changed for about 10 percent of a core.

## App development beside Google's emulator, 24 December 2026

A React Native 0.83 app (Expo 55) in Expo Go 55.0.7, with Metro on the same MacBook Air M2 with 8 GB, on battery without Low Power Mode, Brave closed. One run each, second start of each phone. Memory is the footprint of all processes of the emulator, for ThabiPhone with its app and web view. Processor is percent of one core.

- **ThabiPhone:** Android 14, 2 GB, 2 cores, 720p, 30 pictures per second. The window may have been covered, which saves up to about 25 percent of a core.
- **Google, usual:** emulator 36.6.11 with the hardware settings of a Pixel 10 Pro: Android 17, 2 GB asked, 4 cores, 1280 x 2856.
- **Google, small:** the same emulator with ThabiPhone's image, memory, cores and size.
- **Google, all our options:** as before, with `-lowram -gpu host -no-window`.

| | ThabiPhone | Google, usual | Google, small | Google, all our options |
| --- | --- | --- | --- | --- |
| Memory that Android gets | 2 GB | 4 GB | 4 GB | 2 GB |
| Home screen, 45 s after the start | 2153 MB | 3115 MB | 3158 MB | 2101 MB |
| With the app open | 2188 MB | 3320 to 3444 MB | 3232 MB | 2120 MB |
| Start | 11 to 13 s | 30 to 32 s | 20 s | 16 s |
| Processor, scrolling in Settings | 53 | 620 | not measured | 113 |
| Late frames, scrolling in Settings | 0.4 % | 98 % | not measured | 0.6 % |
| A small edit until the app runs it, median | 0.15 to 0.16 s | 0.25 s | 0.25 s | 0.18 s |
| Metro from an empty cache | 10.7 s | 14.4 s | 11.4 s | not measured |

Google's emulator raises Android's memory to 4 GB unless it is started with `-lowram`. With less than 5 GB free it also draws in software and says so in its log. Both make it heavy on this computer. With the same options it is about as light as ThabiPhone, so the gain comes from the settings and not from another engine.

The first edit test in "Google, usual" stopped after two edits for an unknown reason. The repeat was complete. A Gradle build beside the phone, debugging in Android Studio and native Rust code were not measured.

The tools reached the phone with `ANDROID_ADB_SERVER_PORT=15037` in this comparison. Developer mode has made that unnecessary.

## The engine beside Google's emulator, 24 December 2026

Our engine and Google's emulator 36.6.11, each with its own new phone and the same settings: Android 14 with the Play Store, 2 GB, 2 cores, 720p, 30 pictures per second, `-lowram -gpu host -no-window -feature -Vulkan`. MacBook Air M2 with 8 GB, charging, Brave open. ThabiPhone's own window and Google's window are not in these numbers. Processor is percent of one core, measured from 75 seconds after the start. The video is a local 720p H.264 file.

Five runs each. In the first two, Google's phone was still finishing its first-time work (188 and 54 percent at rest), so the table has the medians of the last three, with all three values behind them. This choice was made after seeing the first six runs.

| | ThabiPhone's engine | Google's emulator |
| --- | --- | --- |
| Full start | 10.7 s (9.7, 10.7, 11.0) | 15.4 s (13.9, 15.4, 18.4) |
| Quick start from a saved state | 2.3 s (2.0, 2.3, 2.4) | 6.1 s (5.9, 6.1, 6.5) |
| Memory at rest | 2037 MB | 2040 MB |
| Memory with the video | 2206 MB | 2199 MB |
| Processor at rest | 8 (4, 8, 10) | 8 (5, 8, 11) |
| Processor, scrolling in Settings | 26 (24, 26, 32) | 16 (15, 16, 54) |
| Late frames, scrolling | 2.3 % (0.6, 2.3, 2.8) | 1.0 % (0.6, 1.0, 1.1) |
| Processor, video | 20 (18, 20, 40) | 20 (20, 20, 56) |
| Opening Settings | 0.36 s | 0.35 s |
| Opening Expo Go | 0.32 s | 0.32 s |
| Opening Chrome | 0.23 s | 0.23 s |

Over all five runs the full start was 11.0 against 13.9 s. ThabiPhone's engine starts faster. In use the two are equal. Google's needed less for scrolling in two of its three runs, but a longer test the same afternoon did not repeat that: two starts each, in the order A G G A, two minutes of rest, then six scrolls each, measured over 6 seconds. The medians of 12 scrolls are 37 percent for ThabiPhone's engine (21 to 44) and 38 for Google's (16 to 49). The quick start of Google's emulator spends about 5 of its 6 seconds before the state is loaded; the reason was not looked for. The time from a touch to the picture was not measured.

### Android paused for 50 seconds

The engine used 1.3 percent of a core instead of about 9, and its memory stayed the same. Android answered 0.6 s after the call that woke it. Its clock was right at once, the internet worked, the Play services still had their connection to Google, and no app had crashed. Longer pauses were not measured.

## Where a start spends its time, 24 December 2026

Android 14, 2 GB, 2 cores, on battery. The kernel reaches Android's `init` after 0.36 seconds. Then nothing happens for 4.1 seconds, until the kernel says `random: crng init done`. `init` needs random numbers, and the engine gives the kernel none, so the kernel collects them from its own clock.

Newer versions of QEMU put a seed into the description of the hardware. The same was tried here with the engine's own `-dtb` option and a description with 64 fresh random bytes:

| | Without the seed | With the seed |
| --- | --- | --- |
| `crng init done` | 4.46 s | 0.00 s |
| Boot completed, two runs each | 10.4 and 11.4 s | 7.0 and 7.1 s |

Google's emulator 36.6.11 has the same wait: 3.1 seconds in one start with the same image.

[engine-patches/0001-give-android-a-random-seed.patch](engine-patches/0001-give-android-a-random-seed.patch) does this in the engine, with a new seed after every restart of the guest. It applies to `external/qemu`, branch `emu-36-1-release`. The option was only used for the test, because the description depends on each phone's settings.

The engine with this patch, build 2, was compared with the one before it, build 1, on the same afternoon: Android 14 with the Play Store, 2 GB, 2 cores, engine only, on the charger, in the order new old old new new old new old.

| | Build 1 | Build 2 |
| --- | --- | --- |
| Full start, median of four | 11.3 s | 6.7 s |
| All four | 10.6, 11.1, 11.5, 17.4 s | 6.3, 6.4, 6.9, 11.4 s |

`crng init done` comes at 0.00 seconds, also after a restart from inside Android, and two starts got different seeds. Android 17 with the Play Store needed 19.1 and 20.9 s for the first start of a new phone and 5.5 s after a shutdown.

One start each with 4 cores (10.1 s) and without Bluetooth (10.0 s) was within the usual variation.

## The picture behind the page, 24 December 2026

Android's picture no longer goes through the web page. Rust copies it into memory that the graphics chip can read (`IOSurface`), and macOS shows it in a layer behind the page. The page is see-through there.

Method: a release build whose window stayed on top and that could switch between both ways while it ran, so each pair shows the same video or the same scrolling, seconds apart and in changing order. MacBook Air M2, 8 GB, on battery without Low Power Mode, with the owner's other apps in use. Android 14, 2 GB, 2 cores, 720p, frame rate 30, window 452 x 718. Each value covers 14 seconds. Energy and instructions are macOS's own counters (`proc_pid_rusage`) for the engine, the app and the two processes of its page.

| Video, three pairs | Through the page | Behind the page |
| --- | --- | --- |
| Energy per second | 418, 493 and 588 mW | 241, 268 and 309 mW |
| Instructions per second, millions | 2497, 2627 and 2683 | 1419, 1494 and 1481 |
| App and page, share of one core | 21.3, 21.1 and 20.4% | 6.2, 6.0 and 6.7% |
| Engine, share of one core | 30, 33 and 35% | 38, 39 and 38% |
| Pictures shown | the same | the same |

| Scrolling, one pair | Through the page | Behind the page |
| --- | --- | --- |
| Energy per second | 562 mW | 356 mW |
| App and page, share of one core | 25.5% | 8.7% |

- **Energy falls by 42 to 47 percent with a video and by 37 percent while scrolling.**
- The engine shows a higher share of a core, but it does the same work: 1189 and 1188 million instructions per second in the first pair. The processor runs slower when it has less to do, so the same work takes a larger share. Shares alone would have hidden most of the gain.
- `WindowServer`, which puts all windows together, is not in the energy. Its share varied from 14 to 36 percent with the other windows, and no difference between both ways was seen.
- The time from a touch to the picture was not measured again.

Minimized with the setting that lets Android rest, the engine used 1 percent of a core. Restored, the window showed the current picture at once.

### A live match in full screen

A cricket match that its broadcaster sent live on YouTube, in Chrome without an account, on the whole screen of the Mac (1470 x 923 points), on the charger, 2 GB. Two stretches of 40 seconds one after the other:

| | First | Second |
| --- | --- | --- |
| Pictures of the video per second | 30.4 | 30.4 |
| Pictures dropped by Android | 0 of 1202 | 0 of 1205 |
| Engine, share of one core | 47% | 49% |
| App and page, share of one core | 8% | 8% |
| Energy per second | 400 mW | 417 mW |

The emulator used 2128 MB. Android reported a playing sound, no crash and no app that stopped answering. Android's own statistics call nearly all pictures late against their planned time, although none was dropped and the rate was even. What the eye sees was only checked in single screenshots. The match was one stream over the web; other players and protected video were not tested.

## Android 14 with 1.5 GB, 24 December 2026

The image with the Play Store, 2 cores, 720p, no window, two runs of each in turn, on battery. Settings, Chrome, YouTube and Photos were opened, and then each was opened again three times.

| | 1536 MB | 2048 MB |
| --- | --- | --- |
| Emulator memory 20 s after the start | 1607 and 1441 MB | 1834 and 1977 MB |
| After using the four apps | 1797 and 1698 MB | 2164 and 2079 MB |
| Apps that had to start again when opened again | 0 of 12, twice | 0 of 12, twice |
| Processes that Android ended for lack of memory | 16 and 19 | 4 and 9 |
| Memory left inside Android | 364 and 432 MB | 547 and 773 MB |

- **It saves about 370 MB on the Mac** once apps have been used.
- In the window with 1536 MB, the page of the Play Store opened up to the sign-in and a 720p video played, without a crash. YouTube asked for an update that needs an account, so no video of its own was tested.
- The engine used 52 to 57 percent of a core for the video in that one run, more than in the runs with 2048 MB above. They were not run side by side, so the reason is not known.
- 2048 MB stays the usual value. The choice of 1536 MB was there before and now says that Android closes apps in the background sooner. Android 17 does not offer it.

## The desktop beside the upright phone, 24 December 2026

Android 14 with the Play Store, 2 cores, our engine 35.3.8, battery. Three runs each, median and range. "Before" is the build before the new interface.

### The upright phone since the new interface

| | Before | Now |
| --- | --- | --- |
| Quick start until the full picture, 6 runs | 4.14 s (3.97 to 4.54) | 3.97 s (3.82 to 4.97) |
| Cold start until the full picture, 10 runs | 8.59 s (7.75 to 9.68) | 8.39 s (8.18 to 12.87) |
| Video in the window, engine | 42.5% | 39.8% |
| Video in the window, memory | 2635 MB (2609 to 2654) | 2662 MB (2658 to 2670) |

- Both starts were measured in turn on 25 December, on a still home screen. Before a repair that day, the start screen made the quick start about 0.4 s slower (4.25 s against 3.86 s, 5 runs each). It painted the whole lake again for each step of the sun, and it faded out in front of the picture. Which of the two cost more was not measured.
- Some of the runs of the video had a hidden window and are left out, so its figures rest on two or three runs.

### Shapes and memory

Without a window, so the cost of showing the picture is missing. Three apps means Settings, Photos and Chrome, in windows on the desktop and one after the other on the upright phone. The video fills Android's screen.

| | Start | Three apps | Video | Video, engine | Video, energy |
| --- | --- | --- | --- | --- | --- |
| Upright 720 x 1280, 2 GB | 1994 MB | 2092 MB | 2184 MB (2183 to 2191) | 61.8% | 148 mW (132 to 154) |
| Desktop 1280 x 720, 2 GB | 2090 MB | 2190 MB | 2291 MB (2274 to 2293) | 63.9% | 323 mW (220 to 571) |
| Desktop 1600 x 900, 2 GB | 2124 MB | 2231 MB | 2335 MB (2323 to 2344) | 62.4% | 176 mW (169 to 341) |
| Desktop 1920 x 1080, 2 GB | 2171 MB | 2292 MB | 2400 MB (2388 to 2405) | 61.9% | 190 mW (186 to 328) |
| Desktop 1600 x 900, 3 GB | 2449 MB | 2554 MB | 2705 MB (2685 to 2768) | 61.0% | 231 mW (228 to 249) |
| Desktop 1920 x 1080, 3 GB | 2519 MB | 2622 MB | 2779 MB (2745 to 2813) | 59.0% | 279 mW (269 to 288) |

- At most one of about 188 pictures was missed in each run. Android closed nothing in the background in any run, so 3 GB brought no gain with these three light apps. An earlier trial at 2 GB closed two.
- Energy differs too much between runs to rank the sizes.

### In the window

Three runs each, 25 December, median and range. The engine and the window are added together in the last two rows.

| | Upright 720 x 1280 | Desktop 1600 x 900 |
| --- | --- | --- |
| At rest, engine | 8.8% (6.2 to 11.6) | 13.7% (11.3 to 31.1) |
| Video, engine | 40.2% (40.1 to 41.7) | 43.2% (42.4 to 45.8) |
| Video, window | 5.9% (5.8 to 5.9) | 7.7% (7.6 to 7.9) |
| Video, missed pictures of about 190 | 0 (0 to 1) | 0 |
| Video, processor in all | 46.1% (45.9 to 47.6) | 51.1% (50.0 to 53.5) |
| Video, energy in all | 210 mW (201 to 211) | 292 mW (251 to 335) |

- The desktop does not reach the figures of the upright phone. A video takes about 5 points more processor and about 40% more energy.
- Three windows standing still took 9.6% and 33.6%, in two runs. In the third, Chrome covered the others, so it does not count.
- The memory of these runs cannot be compared, because the upright phone had many quick starts behind it. See "Shapes and memory".

### Saving when ThabiPhone quits

Saving took 2 to 15 s. With nothing playing and both builds in turn, four runs each, it took 8.7 s before (6.3 to 11.3) and 7.9 s now (6.3 to 13.4). With a video, the builds were not compared in turn. A picture that is read, not read or closed made no clear difference, and neither did pausing the video. In full screen, one quit from outside had not ended after 90 s. The cause is not known.

### Memory over many quick starts

The upright phone, 2 GB, window hidden. "Now" is the build of that day.

| | Before | Now |
| --- | --- | --- |
| Cold start, after 40 s, 4 runs in turn | 2099 MB (2092 to 2104) | 2097 MB (2089 to 2107) |
| First quick start after a cold one, 1 series | 2377 MB | 2536 MB |
| Tenth quick start, same series | 2593 MB | 2766 MB |

- The new build's series began with a cold start of 2284 MB, which none of its four later cold starts repeated, so the series do not show a difference between the builds.
- In both, the first quick start adds 250 to 300 MB and each further one about 24 MB. A cold start takes it back. The reason is not known, and neither is where it ends. One run after more than ten quick starts showed 3401 MB.

### The bar with the processor and memory

25 December 2026, desktop 1600x900 with 2 GB, in the window, against the version before, in turn. Medians with ranges.

| | Before | With the bar's figures |
| --- | --- | --- |
| Quick start until Android is ready, 8 runs | 5.7 s (4.0-7.4) | 5.6 s (3.9-6.2) |
| Video, engine, 3 runs | 43.6 % (42.0-56.4) | 42.6 % (42.3-45.4) |
| Video, window, 3 runs | 6.6 % (5.9-7.8) | 7.6 % (7.0-8.3) |
| Pictures missed, of about 190 | 0 | 0 |

- Each quick start right after another one is slower, from 4 to 6 seconds within 16 starts, in both versions. A normal start of Android ends that. The cause is not known.
- Reading the memory while Android was still loading went with a slower quick start (4.9 against 4.2 s, 6 runs), so the bar measures only once Android has started.

### What the bar shows, checked

25 December 2026, Android 14 desktop with 2 GB. The bar was read five times within 10 seconds, the other tools over the same time.

| | CPU in the bar | Android's `top` | RAM in the bar | `/proc/meminfo` | On the Mac: CPU of one core | On the Mac: memory |
| --- | --- | --- | --- | --- | --- | --- |
| At rest | 3-6 % | 4 % | 49 % | 49 % | 14 % | 2.86 GB |
| Settings open | 3-9 % | 4 % | 49 % | 49 % | 16 % | 2.84 GB |
| Video | 18-20 % | 20 % | 55 % | 55 % | 48 % | 2.94 GB |

- 200 readings cost the phone 0.07 seconds of processor time.
- Android's Settings show the average of three hours and count otherwise. At one moment, 1.11 GB were in use here and 1.26 GB in Android's own report, which also counts parts of apps that it can drop and read again. Such a report takes Android 0.5 seconds.
- Of 2790 MB of the engine, 2022 MB were Android's memory, 468 MB the engine's own and 279 MB graphics. ThabiPhone and its window took about 110 MB. Activity Monitor shows 4.6 GB for the engine, because it counts Android's memory twice.

### The desktop in the shape of the screen

25 December 2026, new Android 14 desktop with 2 GB, each shape after a full start.

| | 1600 x 900 | 1600 x 960 |
| --- | --- | --- |
| Memory of the engine, 4 values | 2161-2236 MB | 2147-2233 MB |
| Window while scrolling, of one core | 8.8-9.2 % | 7.7-8.6 % |

- The processor time of the engine says nothing here: it went from 10 to 183 % of a core within the same shape, because the new phone was still updating its apps.

### The person's wallpaper on the start screen

25 December 2026, desktop 1600x960 with a picture as wallpaper, on battery, window in the background. Five quick starts in a row of this version, then five of the one before (c3e3dcc). From ThabiPhone's start until Android is ready, medians with ranges.

| | Before | With the wallpaper copy and the new windows |
| --- | --- | --- |
| Quick start, 5 runs | 3.86 s (3.69-4.12) | 3.49 s (3.28-3.93) |

- The two were not measured in turn, and quick starts right after each other get slower. So this only shows that the new version is not slower.

### Glass behind the dock

25 December 2026, desktop 1600x960 in a window of 812x563, with an app that draws a new picture all the time. Two spans of 10 s each, in parts of one core.

| | Plain transparency | Glass |
| --- | --- | --- |
| WindowServer | 23 %, 20 % | 22 %, 20 % |
| ThabiPhone's window | 11 %, 11 % | 12 %, 12 % |

The difference is not larger than the one between two spans. While nothing moves, the glass is not drawn again. Real full screen was not measured.

### Version 0.1.1 beside the version before

25 December 2026, on battery, the same copy of one phone for both versions, in turns.

| | Before | 0.1.1 |
| --- | --- | --- |
| Quick start until Android answers | 5.31 s, 5.26 s | 5.28 s, 5.28 s |
| Engine at rest, parts of one core | 12.4 % | 11.7 % |
| Memory of the engine | 4950 MB | 5073 MB |

The memory was measured one after the other, without going back to the copy. It grows with every quick start in both versions, and more after a restart of Android: the same phone had 3425 MB and started in 3.1 to 3.6 s when it was new. The next section has the reason.

After a resize, building an app again took 0.3 s. Bringing an app back after Back took 0.08 s.

### Closing and memory over many quick starts, version 0.1.2

25 December 2026, charging, a new desktop phone with 2 GB, no app opened except Settings, window behind others. Memory is the `footprint` total of the engine 5 to 8 s after the start.

| Start after a full one | Saving, 0.1.1 | Saving, 0.1.2 | Memory, 0.1.1 | Memory, 0.1.2 |
| --- | --- | --- | --- | --- |
| Full start | 2.7 s | 3.8 s | 2126 MB | 2125 MB |
| 1st | 7.2 s | 3.6 s | 3070 MB | 2845 MB |
| 2nd | 9.3 s | 3.5 s | 3162 MB | 2879 MB |
| 9th | not measured | 3.1 s | not measured | 2950 MB |

- An earlier series with 0.1.1 saved in 2.4, 7.0, 9.4, 11.0, 13.2, 15.7 and 18.8 s. A phone in daily use took up to 18.5 s.
- With the used state deleted but the screen on, the memory went from 3107 to 4285 MB in five further starts. With the screen off it stayed between 2847 and 2986 MB for nine quick starts.
- One saving in ten took 5.4 s with 0.1.2, and two quick starts took 5.1 and 7.1 s instead of 2.2 to 3.0 s. The reason is not known.
- The start until the picture was the same in a hidden window, 8.3 against 8.4 s (medians of 9 and 2 quick starts). A visible window shows it sooner.
- Android had only 90 to 265 MB of free memory, so clearing it before saving would gain little.
- The leak itself is in the emulator. The first quick start still adds about 700 MB.

### Version 0.1.5 beside 0.1.2

25 December 2026, on battery, the same desktop phone with 2 GB for both, four pairs in turns, window behind others.

| | 0.1.2 | 0.1.5 |
| --- | --- | --- |
| Quick start | 3.37, 2.90, 2.72, 2.99 s | 3.01, 2.72, 2.95, 3.01 s |
| Closing | 5.26, 5.35, 4.45, 4.41 s | 4.41, 4.53, 4.49, 5.27 s |
| Engine at rest, parts of one core | 12.7, 6.8, 6.3, 7.2 % | 6.8, 5.5, 6.4, 6.6 % |
| Engine while scrolling | 34, 34, 35, 37 % | 31, 31, 31, 33 % |
| Late pictures while scrolling | 3, 3, 3, 3 of 133 | 3, 3, 2, 2 of 126 |
| Memory of the engine | 2937, 2980, 3024, 2983 MB | 2932, 2983, 3074, 3045 MB |

In these runs the window of 0.1.5 was 1070 points wide instead of 812, because it no longer stands upright for a moment first. ThabiPhone itself then took 53 to 65 MB instead of 22 to 25 MB, and scrolling took 176 to 207 mW instead of 85 to 158 mW. So the window got its former size again. Two more runs of 0.1.5 with it: starts 3.38 and 3.16 s, ThabiPhone 23 MB both times, scrolling 172 and 72 mW. One run of 0.1.2 between them: 3.40 s, 24 MB, 89 mW. The computer began to sleep during the last run, so its closing (21 s) says nothing.

### Version 0.1.4 beside 0.1.2

25 December 2026, charging, the same desktop phone with 2 GB for both, in turns (new, old, new, old, old, new), window behind others. "Scrolling" is twelve swipes in Android's Settings. Energy is what macOS counts for the engine's process.

| | 0.1.2 | 0.1.4 |
| --- | --- | --- |
| Quick start | 2.63, 2.65, 3.06 s | 2.90, 2.78, 3.19 s |
| Closing | 4.47, 4.55, 4.85 s | 4.88, 4.47, 5.17 s |
| Engine at rest, parts of one core | 10.2, 9.1, 10.8 % | 10.4, 9.4, 8.1 % |
| Engine while scrolling | 38, 36, 37 % | 44, 38, 36 % |
| Late pictures while scrolling | 3, 2, 2 of 132 | 1, 2, 3 of 130 |
| Memory of the engine | 2881, 3094, 3154 MB | 2903, 3050, 3242 MB |
| Memory of ThabiPhone | 25, 24, 24 MB | 25, 25, 25 MB |

Two starts of the same version differ by up to 0.4 s, two closings by up to 0.7 s. The starts of 0.1.4 were 0.1 to 0.3 s longer in each pair, which three pairs cannot tell from chance. The memory grew from run to run in both versions, by about 70 MB, with Settings left open.

What the new features do when they are used:

| | Without | With |
| --- | --- | --- |
| Eco mode, an app that moves all the time | 30 pictures/s, 310 to 366 mW | 27 to 28 pictures/s, 64 to 69 mW |
| Eco mode, first minutes after a full start | 5200 mW | 115 mW, and the work takes longer |
| Copying 300 MB into the phone | 1.0 to 1.3 s | 5.2 to 6.0 s in eco mode, so ThabiPhone's own copies switch it off |
| Asleep | 8 to 10 % of a core | 0.8 % of a core, 0 mW |
| Free memory, once | 829 MB available in Android | 1154 MB. The engine's memory on the Mac stayed the same |

### Version 0.1.6 with its new engine, against 0.1.2

25 December 2026, on battery, the same desktop phone with 2 GB. A saved state belongs to one engine, so the versions ran in blocks of one full start and two quick ones, twice each.

| | 0.1.6 | 0.1.2 |
| --- | --- | --- |
| Quick start | 2.36, 2.69, 2.94, 2.84 s | 2.96, 2.43, 2.91, 2.85 s |
| Full start | 7.18 s | 7.36, 7.69 s |
| Closing | 5.45, 4.60, 4.49, 5.12, 5.64 s | 4.75, 4.48, 4.78, 4.94, 5.25, 4.42 s |
| Memory of the engine after a quick start | 2758, 2801, 2769, 2806 MB | 2743, 2776, 2734, 2769 MB |

The window in front, two runs each, on the home screen and with a test app that moves all the time:

| | 0.1.6 | 0.1.2 |
| --- | --- | --- |
| Memory of ThabiPhone | 68, 57 MB | 55, 60 MB |
| Engine at rest, of one core | 20.1, 22.1 % | 18.0, 15.6 % |
| Engine with moving pictures | 45.7, 46.0 % | 45.7, 45.6 % |
| ThabiPhone with moving pictures | 12.0, 12.2 % | 12.1, 12.3 % |
| Late pictures, of about 450 | 0, 0 | 0, 0 |
| Closing | 4.37, 4.98 s | 5.03, 4.35 s |

- ThabiPhone takes about 25 MB while macOS hides its window and 55 to 75 MB while it draws, in both versions. Pictures of the screen are the difference. Compare only windows in the same situation.
- Two runs cannot tell whether the engine's rest differs. With a hidden window it was 7.8 to 9.7 % against 9.8 to 14.1 %.
- One closing of 28 s was left out. By the log ThabiPhone had ended after about 5 s, and the timer had mistaken another program for it.
- A real video and scrolling with the window in front were not measured.

The disk of the phone: 5002 MB, 5865 MB with a file of 1200 MB, 4675 MB after deleting it and `sm fstrim`. A file written before the engine was killed was whole afterwards.

### Version 0.1.7 against 0.1.2

25 December 2026, on battery, the same phone and the same blocks. Its window lay behind another one. Camera, microphone and notifications were off, as they are at first.

| | 0.1.7 | 0.1.2 |
| --- | --- | --- |
| Quick start | 3.23, 2.89, 2.48, 2.91, 3.04, 2.52 s | 2.85, 2.97, 2.60, 2.56 s |
| Full start | 7.19 s | 7.54, 7.40 s |
| Closing | 5.01, 4.55, 4.78, 4.48, 4.37, 4.71 s | 5.54, 4.38, 4.66, 4.53 s |
| Memory of the engine after a quick start | 2771, 2817, 2787, 2820, 2765, 2809 MB | 2666, 2740, 2740, 2807 MB |
| Engine at rest after a quick start, of one core | 13.7, 7.1, 8.0, 8.1, 10.3, 9.3 % | 13.4, 13.2, 11.7, 9.9 % |

The window in front, one run each, with a test app that moves all the time:

| | 0.1.7 | 0.1.2 |
| --- | --- | --- |
| Engine | 46.4 % | 49.2 % |
| ThabiPhone | 12.3 % | 11.3 % |
| Late pictures, of about 450 | 0 | 0 |
| Closing | 4.89 s | 4.78 s |

The window in front, 40 s after the start, over 20 s. The first run of each followed a full start, after which Android still has work of its own:

| | 0.1.7 | 0.1.2 |
| --- | --- | --- |
| Engine at rest, of one core | 20.5, 6.2 % | 15.6, 6.6 % |
| ThabiPhone at rest | 0.5, 0.6 % | 0.6, 0.5 % |
| Memory of ThabiPhone | 66, 62 MB | 75, 51 MB |

- In the blocks ThabiPhone took 62 to 74 MB against 22 to 25 MB. The reason was the window: since 0.1.5 its first size is larger, and it reached under a see-through edge of the window in front, so macOS went on drawing it. With a solid window in front, both versions took 24 MB. This also explains the numbers of 0.1.6.
- 0.1.2 does not open the database of 0.1.7, which has two more columns. For the comparison the number of its version was set back on the test phone.

