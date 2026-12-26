# ThabiPhone for Windows

The plan and the working instructions for the Windows version. All of it happens on the branch `windows` of [thabiphone](https://github.com/Mphoola/thabiphone) and [thabiphone-engine](https://github.com/Mphoola/thabiphone-engine), and GitHub's Windows machines build and test it. `main` stays as it is until the owner has tried the result.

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

Not part of the first version, because their code exists only for macOS: drawing Android's picture directly with the graphics chip (it goes through the page instead), glass behind the dock, screen recording, notifications, the shared folder, and Android apps in the Start menu.

## What is known

- GitHub's free machine `windows-2022` can create virtual machines with the Windows Hypervisor Platform, so real Android can be tested there. It has no graphics chip and no sound, so those need a real computer. Debug builds take `THABIPHONE_GPU=swiftshader_indirect` for it.
- On a person's computer that platform is usually off. It is switched on in "Turn Windows features on or off", as "Windows Hypervisor Platform", followed by a restart.
- Google's Android 14 image with the Play Store for `x86_64` also runs apps made only for ARM. The one without Google does not.
- The Windows parts of the engine's recipe come from [lineageos-avd/android-emulator](https://github.com/lineageos-avd/android-emulator). Our own build of it has been used since 26 December 2026.
- The random seed at the start is made for ARM only. Giving disk space back is not proven on Windows.
- adb comes from MSYS2, built from source there. On Windows adb always uses `%USERPROFILE%\.android` for its own key, so ThabiPhone gives it a second key for its phones.
- An app without a console makes Windows open a black window for every console program it starts. ThabiPhone takes an invisible console at its start instead.

- Real Android 14 started on GitHub's Windows machines on 25 December 2026, in 93 and 131 seconds without a graphics chip. That says nothing about a real computer.
- On `windows-2022` the virtual machine is often refused with `WHPX: Failed to setup partition, hr=c0350005`, also on a processor where a small program of our own got one with the same settings. The same kind of processor accepted it in one run and refused it in another. On `windows-2025` it has worked each time. The cause is not known, so older versions of Windows may have the problem too.
- On Windows `emulator.exe` starts the real engine as a second process. ThabiPhone finds its number in the engine's own description, and ends both together.

## Going on

1. Read the newest runs of both branches: `gh api "repos/Mphoola/thabiphone/actions/runs?branch=windows&per_page=3"`.
2. Fix the first task that is red. This finds most mistakes without waiting for GitHub: `cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets --target x86_64-pc-windows-gnu -- -D warnings`.
3. Commit, push to `windows`, and wait for the next run.

## Open on 26 December 2026

- After a saved phone continues, Home does nothing (`tests/saved.rs`, three runs). The key does reach Android, and Android's own `input keyevent HOME` does nothing either, so ThabiPhone's input is not the cause. Idea, not proven: the test opens Settings before Android has ended its own setup, and Android ignores Home until then. The test now waits for that and prints it.
- Never tried: a real Windows PC, sound, a graphics chip, speed, full screen, the Play Store image, installing APKs.
