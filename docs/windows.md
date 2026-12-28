# ThabiPhone for Windows

The plan and the working instructions for the Windows version. GitHub's Windows machines build and test it, with an engine from the branch `windows` of [thabiphone-engine](https://github.com/Mphoola/thabiphone-engine). It joined `main` on 27 December 2026, as an early test version.

## Rules

- The Mac version keeps working. Code for one system stays in its own file in `src-tauri/src/platform/`.
- Real Android only. Never slow processor emulation (`-accel on` stays), and a failure is never hidden.
- Never skip or weaken a test to make it pass. A test that cannot work on Windows says why.
- `src-tauri/src/engine/android_emulator/adb.rs` is not changed.
- An installer contains only the engine that thabiphone-engine built itself. Android is downloaded from Google by the person's own ThabiPhone.
- No statement about speed without a measurement on a real computer.

## Tasks

| | Task | Done when |
| --- | --- | --- |
| 1 | Build the engine for `windows-x86_64` | `Windows engine build` in thabiphone-engine is green |
| 2 | Build ThabiPhone and pass its tests | the job `check` of `.github/workflows/windows.yml` is green |
| 3 | Offer Android 14 for Intel and AMD processors | `image/catalog.rs` lists both images with Google's checksums |
| 4 | Start real Android, use its screen, save it and go on | the job `android` is green |
| 5 | Make an installer (NSIS) | it is attached to a run, with our own engine inside |
| 6 | Try it on a real Windows computer | the owner has used it: start, sound, full screen, installing an app |

Not part of the first version, because their code exists only for macOS: drawing Android's picture directly with the graphics chip (it goes through the page instead), glass behind the dock, keeping the screen on during a video, screen recording, notifications, the shared folder, and Android apps in the Start menu.

## What is known

- GitHub's free machine `windows-2022` can create virtual machines with the Windows Hypervisor Platform, so real Android can be tested there. It has no graphics chip and no sound, so those need a real computer. Debug builds take `THABIPHONE_GPU=swiftshader_indirect` for it.
- On a person's computer that platform is usually off. It is switched on in "Turn Windows features on or off", as "Windows Hypervisor Platform", followed by a restart.
- Google's Android 14 image with the Play Store for `x86_64` also runs apps made only for ARM. The one without Google does not.
- The Windows parts of the engine's recipe come from [lineageos-avd/android-emulator](https://github.com/lineageos-avd/android-emulator). Our own build of it has been used since 26 December 2026.
- The random seed at the start is made for ARM only. Giving disk space back is not proven on Windows.
- adb comes from MSYS2, built from source there. On Windows adb always uses `%USERPROFILE%\.android` for its own key, so ThabiPhone gives it a second key for its phones.
- `adb shell` reads its input as text on Windows, so files would arrive damaged. ThabiPhone sends them as base64 there (`adb/transfer.rs`).
- An app without a console makes Windows open a black window for every console program it starts. ThabiPhone takes an invisible console at its start instead.

- Real Android 14 started on GitHub's Windows machines on 25 December 2026, in 93 and 131 seconds without a graphics chip. That says nothing about a real computer.
- `windows-2022` with an AMD processor refuses the virtual machine (`WHPX: Failed to setup partition, hr=c0350005`), because the engine switches XSAVE off before Windows 11. Intel processors there and `windows-2025` accept it. Engine patch `0003-keep-xsave-on-windows-server-2022.patch` leaves XSAVE on for that version. Windows 10 still runs with XSAVE off, as in Google's own source, and is not tried yet.
- The engine set the processor's clock (TSC) again and again while Android ran. Android then found the processors apart ("TSC warp") and read the slow HPET instead. Engine patch `0004-keep-the-processors-clock-steady.patch` repairs that. Both engines on the same GitHub machines on 27 December 2026, with the processor drawing, two starts each: Intel Xeon 8573C 115 and 112 s before, 72 and 72 s after. AMD EPYC 9V74, two machines: 74 to 77 s before, 73 to 78 s after. Android does not use this clock on AMD at all, because it is not told there that the clock is constant. That is open.
- A continued Android could freeze: Android's kernel reported "Possible timer handling issue on cpu=0", adb stayed offline, or Android did not shut down. The saved state lacked an interrupt that the engine had handed to a virtual processor and Android had not taken yet. Engine patch `0006-save-an-interrupt-that-is-on-its-way.patch` repairs that. On 27 December 2026, on 12 GitHub machines, with timers that end all the time on both processors: 118 of 194 continued starts froze before, 0 of 700 after. In the ordinary test `saved` it was 3 of 36 before.
- Open: in the same test the engine ended by itself while saving, or did not save, 3 times in 894, with the old and the new engine (`0xc0000005` once). The next start is then a full one.
- DirectX instead of OpenGL (`-gpu angle_indirect`, engine patch `0005-let-angle-draw-on-windows.patch`) is not usable yet: with Microsoft's software driver the engine ended by itself after 87 s, while Android started. The cause is open, and it was never tried with a real graphics chip. ThabiPhone does not use it.
- On Windows `emulator.exe` starts the real engine as a second process. ThabiPhone finds its number in the engine's own description, and ends both together.

## Plan: Android runs from the first installation

Android needs the feature "Windows Hypervisor Platform", which most computers have switched off. BlueStacks most likely runs there because it installs a driver of its own. ThabiPhone takes Microsoft's way: a driver would have to be signed and could stop the whole computer, and Google's ends on 31 December 2026.

| | Step | State |
| --- | --- | --- |
| 1 | The installer looks whether Windows is ready. If it is, it asks nothing | Built |
| 2 | If the feature is off, the installer asks once, Windows asks for the administrator's permission, and the last page offers the one restart. "No" still installs ThabiPhone | Built |
| 3 | ThabiPhone has the same button, for people who said no or switched it off later | Built |
| 4 | One message for each cause: the feature is off, a restart is missing, virtualization is off in the BIOS or UEFI settings | Built |
| 5 | `scripts/installer-check.ps1` goes through the installer on GitHub's machine | With each change |
| 6 | An ordinary computer with Windows 10 or 11 | First try on 27 December 2026: installing and switching on worked, with one restart too many. Android did not appear, because the graphics chip of 2011 (Intel HD Graphics 2000) has only OpenGL ES 2 for it and SurfaceFlinger ended again and again. With the processor drawing it started; in ThabiPhone since 0.1.14, not tried there yet |

- `platform/virtualization_windows.rs` decides and switches. The installer (`src-tauri/installer/hooks.nsh`) asks it through `thabiphone.exe --virtualization` and `--switch-on-virtualization`, so there is one place for this.
- The installer and ThabiPhone run without an administrator's rights. Only Windows' own `dism.exe` gets them.
- No app can change the BIOS setting. ThabiPhone switches the feature on first and then restarts into the settings (`shutdown /r /fw`), so one restart is enough. Computers without UEFI cannot open them that way, and ThabiPhone then says which keys do.
- If the feature is on and the computer has restarted, but the message stays, another program may have told Windows not to start its hypervisor. An administrator can undo that with `bcdedit /set hypervisorlaunchtype auto` and a restart. ThabiPhone does not change the way Windows starts by itself.

## Going on

1. Read the newest runs of both branches: `gh api "repos/Mphoola/thabiphone/actions/runs?branch=windows&per_page=3"`.
2. Fix the first task that is red. This finds most mistakes without waiting for GitHub: `cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets --target x86_64-pc-windows-gnu -- -D warnings`.
3. Commit, push to a branch of its own or `windows`, and wait for the next run.

## Open on 27 December 2026

- Solved: Home did nothing after a saved phone continued, because the test opened Settings before Android had ended its own setup. The test now waits for it.
- Never tried: a real Windows PC, sound, a graphics chip, speed, full screen, the Play Store image, installing APKs other than ThabiPhone's own home app.
