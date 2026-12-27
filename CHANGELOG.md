# What has changed in ThabiPhone

The newest version is at the top.

## 0.1.16 (28 December 2026)

### Fixed

- **Windows: a saved phone no longer freezes when it continues.** An interrupt that was on its way to a processor was missing in the saved state, and this processor's timer could then stand still. In a hard test with a busy Android the old engine froze after 118 of 194 continued starts, the new one after none of 700. The first start after this update is a full one.

## 0.1.15 (27 December 2026)

### Changed

- **Windows: a new build of the Android engine that keeps the processor's clock steady.** On a test machine with an Intel processor Android was ready after 72 instead of 113 seconds. On machines with an AMD processor nothing changed. The first start after this update is a full one, because a phone saved by the old engine does not fit the new one.

## 0.1.14 (27 December 2026)

### Fixed

- **Windows: Android starts on computers with an old graphics chip.** It never got ready where the chip has only OpenGL 3.1, such as Intel HD Graphics 2000. ThabiPhone notices that now, lets the processor draw, and says so. Android works then, but slower.

## 0.1.13 (27 December 2026)

### Changed

- **Windows: one restart instead of two.** If virtualization is switched off in the computer's BIOS or UEFI settings, ThabiPhone prepares Windows first and then restarts into these settings.

### Fixed

- "Android starts" could stay on the screen forever. ThabiPhone now says when a start takes longer than usual, and ends it after 10 minutes with the reason. The engine's log of the start before is kept.

## 0.1.12 (27 December 2026)

### Fixed

- On a slow computer, a phone that continues could keep a dark screen and a clock that is behind, because ThabiPhone gave up too early. It now goes on trying while the phone is open.

## 0.1.11 (27 December 2026)

### New

- **Windows: ready from the first installation.** If "Windows Hypervisor Platform" is off, the installer offers to switch it on. Windows asks for permission, and the computer restarts once. A computer that is ready is not asked anything.
- The same button is in ThabiPhone, for everybody who said no at first.

### Changed

- ThabiPhone says what keeps Android from running on Windows: the feature that is off, a restart that is missing, or the BIOS setting. It named a driver before that nobody needs.

## 0.1.10 (26 December 2026)

### New

- The Mac's screen stays on while a video plays in Android, in full screen and in the window. ThabiPhone does what video players do: the screen saver and sleep wait until the video has ended, and closing the lid works as always.
- That holds only while ThabiPhone is in front. After another app has come to the front the Mac behaves as usual at once, and after a pause of the video within a minute. Music alone does not keep the screen on.
- It asks Android at most every 45 seconds, and only when nobody has touched it for that long.
- **ThabiPhone for Windows, as an early test version**: Android 14 for Intel and AMD processors, with our own engine and the Windows Hypervisor Platform, and an installer that GitHub makes with each change. It passes the tests with real Android on GitHub's Windows machines, but was not tried on an ordinary computer yet. The screen that stays on, screen recording, notifications, the shared folder and apps in the Start menu are not in it.

### Changed

- A phone that is still starting gets as long as a start may take to shut down. On a slow computer it was given up after a minute.
- A new desktop of an Android with buttons at its lower edge no longer shows them. The dock has the same ones, and the white strip with Android's own app bar is gone. A new desktop also always begins with the lake.
- Android's clock is right at once after a saved phone goes on or wakes from a pause. It could stay behind by as long as the phone was away.

## 0.1.9 (25 December 2026)

### New

- ThabiPhone has a new icon: a phone with a sunset at the lake, as in the app's own logo. It replaces the green placeholder.

## 0.1.8 (25 December 2026)

### New

- ThabiPhone's own code has a licence: the GNU General Public License, version 3. Settings shows it under About.
- Settings also names every open-source package in ThabiPhone, with its licence. The list is made with each build, from what is really inside.
- A new README, and a page for developers in `docs/development.md`.

### Fixed

- The sign that shows a running recording is red again, and "Exit full screen" looks like a button again.
- With the light look, the title bar of the phone's window was white and its buttons could not be seen while another window was in front. It is now dark in every look, like the bar below it.

## 0.1.7 (25 December 2026)

### New

- **Android apps among the Mac's own apps**: right-click an app in "All apps" and choose "Add to Mac". It then has its own icon in Applications, in the folder ThabiPhone Apps in your home folder, and you can drag it into the Mac's Dock. A click starts ThabiPhone if needed and opens the app. "Remove from Mac" in the same menu takes it away again.
- **Android's notifications on the Mac**: switch them on in Settings and choose the apps. Codes for signing in and contents that an app wants to keep hidden are never shown, only that something came. ThabiPhone stores none of them. While at least one app is chosen, the phone does not sleep when you do not use it, but stays in eco mode.
- **Mini window** in the "…" menu: only Android's picture in a small window above all others, with sound. Escape or the button at the top right brings the full window back.
- **Camera and microphone** of the Mac for apps in Android, each with its own switch in the phone's settings. Both are off until you want them, and macOS asks you the first time. Android sees the Mac's camera as its back camera. A sign in the bar shows that Android can use them. After a change, Android starts from the beginning once.

### Corrected

- If a crash or an empty battery took ThabiPhone's desktop out of Android, it now comes back by itself. After an update, ThabiPhone also waits until Android has written it to its disk.

With the new features off, starting, closing, memory and moving pictures were compared with 0.1.2 and are the same within the usual spread.

## 0.1.6 (25 December 2026)

### New

- **Power button** at the bottom left of "All apps", and in the toolbar of an upright phone:
  - **Lock** asks for your code at once, and open apps stay open. The keys Control, Command and L do the same. A phone without a code offers to choose one.
  - **Sleep** pauses Android and turns the window dark until you click or press a key. Moving the mouse does not wake it. If sound, a download or a recording still runs, it says so first.
  - **Restart** starts Android from the beginning, after a question.
  - **Shut down** does the same as closing the window.
- **Shared folder**: what you put into the folder ThabiPhone in your home folder appears in Android, and the other way round. Switch it on in Settings, under Files, and open it from the "…" menu. Nothing is deleted because the other side deleted it, and when both sides changed a file, both versions stay. Off, it costs nothing.

### Better

- **The phone's disk gets smaller again**: when you delete apps or files in Android, the Mac gets the space back. ThabiPhone does that once a day while you do not use the phone. This needs a new version of our engine, so the first start after the update begins from the beginning and takes longer. Your apps and files stay.

Starting, closing, memory and moving pictures were compared with 0.1.2 and are the same within the usual spread.

### Corrected

- **Escape** closes menus, questions and the list of all apps.

## 0.1.5 (25 December 2026)

### New

- **Your own sign-in screen**: a desktop phone with a PIN, password or pattern now asks for it on your wallpaper, like a computer. Type at once and press Enter. It tells you when the code is wrong, and how long Android makes you wait after too many tries. Android itself still checks the code, and ThabiPhone never stores it.
- **Eight photos of Lake Malawi** as wallpapers, next to the drawn lake. Their photographers are named in Settings, under the licences.
- **Record the screen** with sound from the "…" menu. The films go to your Movies folder, and a red sign shows while it records.

### Better

- **New opening and closing screens**: a photo of Lake Malawi over the whole window, the name ThabiPhone in the middle, and one thin loader below it. Then it fades into your desktop. A start that takes long says so.
- The bar at the top comes only with the desktop, and not on the opening, sign-in and closing screens. In full screen, the way out there comes when the mouse is at the upper edge.
- ThabiPhone's memory no longer grows with every start on a phone with a screen lock, either.

### Fixed

- The window no longer flashes white, or stands upright for a moment, when it opens.
- The fisher's boat and the sun on the water were missing in the drawn lake on the desktop.

## 0.1.4 (25 December 2026)

### New

- **Eco mode**: while you work in another app, Android uses only the Mac's economical cores, so the Mac stays cool. It gets everything back as soon as you return, and it is never slowed down while it plays sound. On by default, with a switch in Settings.
- **Sleep when idle**: Android pauses after 10 minutes without use, unless it plays sound, downloads or installs something. It wakes when you move the mouse over it. Settings has 5, 10 and 30 minutes, and never. Messages and alarms wait until it wakes.
- **Free memory** in the "…" menu closes what Android keeps in the background, and tells how much apps got back. Open apps stay open. The Mac itself gets this memory back when ThabiPhone closes.

## 0.1.3 (25 December 2026)

### Better

- The back arrow in an app's title bar is hidden while the app is on its first page, and comes back once there is something to go back to. Android does not tell this of every app. Of the others, the arrow is hidden until you press something in the app.

## 0.1.2 (25 December 2026)

### Fixed

- Closing ThabiPhone no longer takes longer every time. It had grown from about 3 to 19 seconds, and now stays at about 3 to 5 seconds.
- ThabiPhone's memory no longer grows with every start. A video that was playing when you closed ThabiPhone may be paused at the next start. A phone with a PIN or another screen lock does not get this part yet.

## 0.1.1 (25 December 2026)

### New

- **Close all** in the recent apps closes every open app at once.
- **On-screen keyboard** is a switch in the "…" menu, and in the toolbar of an upright phone. It is off until you want it, because you type on your computer's keyboard. Each phone remembers it.
- This list of changes, and a version number for every new installer.

### Better

- An app that kept its old size after you resized its window now refreshes by itself, and keeps the size you gave it. ThabiPhone only asks first when you may be typing or playing something.
- The back arrow no longer makes an app disappear when there is nothing to go back to.

### Fixed

- The wallpaper fills a maximized ThabiPhone window, with no empty space at the left and right.

## 0.1.0 (23 to 25 December 2026)

Everything before had the same number. These are the most important steps, by day.

### 25 December

- Apps open at their right size, so that apps like Facebook no longer leave a part of their window white. Time, sound, notifications and Wi-Fi moved to the top right. The dock became glass.
- Windows can be resized at every edge and fill the whole screen. Your wallpaper is there from the start and behind the recent apps.
- You can change the wallpaper, and the desktop has the shape of your Mac's screen.
- You choose which apps are in the dock and on the desktop.
- The bar shows how much processor and memory the phone uses, and stays in full screen with the way out. Closing an app with its X also takes it off the recent apps.
- New phones are desktops.

### 24 December

- The desktop: a wide Android with apps in windows.
- The start screen with the lake, which follows the hour of the day.
- Android starts about 4 seconds sooner with our own build of the engine, and no longer keeps a processor core busy for nothing.
- macOS shows Android's picture directly, without a detour through the page.
- The Play Store, full screen and faster starts.
- Android's developer tools can use the running phone.

### 23 December

- The first versions: creating and starting phones, the screen with mouse and keyboard, installing apps from files, and ThabiPhone's own engine, so that Android Studio is not needed.
