// The only file that talks to Rust. Everything else calls these functions.
import { Channel, invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";

export class BackendError extends Error {
  constructor(code, message) {
    super(message);
    this.name = "BackendError";
    this.code = code;
  }
}

async function call(command, args) {
  try {
    return await invoke(command, args);
  } catch (error) {
    // Our commands reject with { code, message }. Tauri itself rejects with text.
    throw new BackendError(error?.code ?? "unknown", error?.message ?? String(error));
  }
}

export const getPlatformInfo = () => call("get_platform_info");
// Windows asks the person. Answers whether the computer has to restart.
export const switchOnVirtualization = () => call("switch_on_virtualization");
export const openFirmwareSettings = () => call("open_firmware_settings");
export const restartComputer = () => call("restart_computer");
export const getSettings = () => call("get_settings");
export const updateSettings = (settings) => call("update_settings", settings);
// `{ on, apps }`: whether Android's notifications show on this computer, and of which
// packages. The first time it is switched on, macOS asks the person.
export const getNotes = () => call("get_notes");
export const chooseNotes = ({ on, apps }) => call("choose_notes", { on, apps });
export const getEngineStatus = () => call("get_engine_status");
export const getLicences = () => call("get_licences");
export const getImages = () => call("get_images");
export const selectImage = (id) => call("select_image", { id });
export const removeImage = (id) => call("remove_image", { id });
export const discardImageDownload = (id) => call("discard_image_download", { id });
export const cancelImageDownload = () => call("cancel_image_download");

// Rust refuses to download without an accepted licence.
export function downloadImage(id, { licenseAccepted, onProgress }) {
  const progress = new Channel();
  progress.onmessage = onProgress;
  return call("download_image", { id, licenseAccepted, progress });
}

export const getDevices = () => call("get_devices");
export const createDevice = (device) => call("create_device", { device });
export const createFirstPhone = () => call("create_first_phone");
export const updateDevice = (id, settings) => call("update_device", { id, settings });
export const deleteDevice = (id) => call("delete_device", { id });
export const startDevice = (id) => call("start_device", { id });
export const stopDevice = (id, { force = false } = {}) => call("stop_device", { id, force });
export const restartDevice = (id) => call("restart_device", { id });
export const forceQuit = () => call("force_quit");

export const showPhone = (id) => call("show_phone", { id });
export const showManager = () => call("show_manager");
export const phoneSeen = (id, seen) => call("phone_seen", { id, seen });
// `shape` is the short side of Android's picture by the long one.
export const setMini = (wish) => call("set_mini", wish);
export const shapePhone = (shape) => call("shape_phone", shape);

// Only what Rust tells this window, and not what it tells the other one.
const listenHere = (event, handler) =>
  listen(event, ({ payload }) => handler(payload), { target: getCurrentWebviewWindow().label });

export const onShowDevice = (handler) => listenHere("show-device", handler);
// A launcher on the Mac was opened. `takeApp` tells once which app it was for.
export const onOpenApp = (handler) => listenHere("open-app", handler);
export const takeApp = () => call("take_app");
export const onDragging = (handler) => listenHere("dragging", handler);
// Gets { file } for an app, { files } for anything else, or { error }. Rust
// remembers what was dropped, as it does in chooseApk.
export const onDropped = (handler) => listenHere("dropped", handler);
export const onSettingsChanged = (handler) => listen("settings-changed", handler);
export const onApplicationsChanged = (handler) => listen("applications-changed", handler);
export const onDevicesChanged = (handler) => listen("devices-changed", handler);
export const onQuitting = (handler) => listenHere("quitting", handler);
export const onQuitFailed = (handler) =>
  listenHere("quit-failed", ({ code, message }) => handler(new BackendError(code, message)));

export const getApplications = (id) => call("get_applications", { id });
export const getHistory = (id) => call("get_history", { id });
// Null when the person closed the file dialog. Rust remembers the file.
export const chooseApk = () => call("choose_apk");
export const openApplication = (id, packageName) =>
  call("open_application", { id, package: packageName });
export const uninstallApplication = (id, packageName) =>
  call("uninstall_application", { id, package: packageName });

export function installApk(id, { onProgress }) {
  const progress = new Channel();
  progress.onmessage = onProgress;
  return call("install_apk", { id, progress });
}

// Copies the dropped files into the phone's Download folder.
export function sendFiles(id, { onProgress }) {
  const progress = new Channel();
  progress.onmessage = onProgress;
  return call("send_files", { id, progress });
}

// Android's keyboard on the screen. Each phone remembers whether it is there.
export const isKeyboardShown = (id) => call("is_keyboard_shown", { id });
export const showKeyboard = (id, shown) => call("show_keyboard", { id, shown });

// Answers when Android has the home screen and the keyboard that the device needs.
export const prepareDesktop = (id) => call("prepare_desktop", { id });
// Gives the desktop the shape of its place in the window. Answers with its new size.
export const shapeDesktop = (id, { width, height }) => call("shape_desktop", { id, width, height });
export const getLaunchables = (id) => call("get_launchables", { id });
export const getWindows = (id) => call("get_windows", { id });
export const openWindow = (id, app) =>
  call("open_window", { id, package: app.package, activity: app.activity });
// `task` is the number of a window, and `bounds` are its edges in Android's pixels.
export const resizeWindow = (id, task, bounds) => call("resize_window", { id, task, bounds });
export const maximizeWindow = (id, task, activity) => call("maximize_window", { id, task, activity });
export const restoreWindow = (id, task, activity, bounds) =>
  call("restore_window", { id, task, activity, bounds });
export const minimizeWindow = (id, task) => call("minimize_window", { id, task });
// For an app that keeps the size it had when it started.
export const staysUpright = (id, task) => call("stays_upright", { id, task });
export const fitWindow = (id, task, activity) => call("fit_window", { id, task, activity });
// Whether a text field waits for keys, or sound plays.
export const isBusy = (id) => call("is_busy", { id });
// The app comes back where it was, with the size of its window. False if Android could not do that.
export const refreshWindow = (id, task, activity) => call("refresh_window", { id, task, activity });
export const bringBack = (id, app, framed) =>
  call("bring_back", { id, package: app.package, activity: app.activity, framed });
export const isOnline = (id) => call("is_online", { id });
export const showNetwork = (id) => call("show_network", { id });
export const closeApp = (id, app) => call("close_app", { id, package: app.package });
export const closeAllApps = (id) => call("close_all_apps", { id });
// `place` is "desktop" or "dock".
export const keepApp = (id, app, place, kept) =>
  call("keep_app", { id, package: app.package, place, kept });
export const arrangeDock = (id, packages) => call("arrange_dock", { id, packages });
// The packages with a launcher among the Mac's apps, or null. The other two answer the same.
export const getMacApps = () => call("get_mac_apps");
export const addToMac = (app) => call("add_to_mac", { package: app.package, name: app.name, icon: app.icon });
export const removeFromMac = (app) => call("remove_from_mac", { package: app.package });
export const showNotifications = (id) => call("show_notifications", { id });
// Apps that are closed with their X are let go completely meanwhile. Answers
// when Android has ended.
// `onHappened` gets "closed" for an app, "wallpaper" for another wallpaper,
// "locked" when Android has shut its lock and "network" when a connection comes or goes.
export function followDesktop(id, onHappened) {
  const happened = new Channel();
  happened.onmessage = onHappened;
  return call("follow_desktop", { id, happened });
}
// Android's screen lock: null, or "pin", "password" or "pattern".
export const expectsLock = (id) => call("expects_lock", { id });
export const getLock = (id) => call("get_lock", { id });
// Both answer with null once it is open, and with `{ kind, wait }` otherwise.
// `code` is `{ text }` or `{ pattern }` and is not kept anywhere.
export const openLock = (id) => call("open_lock", { id });
export const unlock = (id, code) => call("unlock", { id, code });
// The power button. False if Android has no code, because nothing would be locked then.
export const lockDevice = (id) => call("lock_device", { id });
export const chooseCode = (id) => call("choose_code", { id });
// Whether sleep would interrupt sound, a download, a copy or a recording.
export const isWorking = (id) => call("is_working", { id });
export const sleepDevice = (id) => call("sleep_device", { id });
export const closePhone = () => call("close_phone");
export const setWallpaper = (id, light) => call("set_wallpaper", { id, light });
export const setPhoto = (id, photo) => call("set_photo", { id, photo });
// What the desktop showed last: `{ lake }` with a light, `{ picture }`, or null.
export const getWallpaper = (id) => call("get_wallpaper", { id });
export const chooseWallpaper = (id) => call("choose_wallpaper", { id });
export const moreWallpapers = (id) => call("more_wallpapers", { id });

// What the phone and ThabiPhone use. `getUsage` adds the storage. Both tell the
// same reading when they are asked at the same time.
// How many bytes became free inside Android.
export const freeMemory = (id) => call("free_memory", { id });
export const getLoad = (id) => call("get_load", { id });
export const getUsage = (id) => call("get_usage", { id });
export const getConnection = (id) => call("get_connection", { id });
export const getDeveloper = () => call("get_developer");
export const onDeveloperChanged = (handler) => listen("developer-changed", handler);
export const addPort = (id, port) => call("add_port", { id, port });
export const removePort = (id, port) => call("remove_port", { id, port });

export const openScreen = (id, { width, height }) => call("open_screen", { id, width, height });
export const closeScreen = (stream) => call("close_screen", { stream });
export const sendInput = (id, inputs) => call("send_input", { id, inputs });
export const toggleSound = (id) => call("toggle_sound", { id });
export const rotateDevice = (id, rotation) => call("rotate_device", { id, rotation });
export const paste = (id) => call("paste", { id });
export const takeScreenshot = (id) => call("take_screenshot", { id });
// Answers when the recording has ended, with the path of the film.
// Switches the shared folder on and shows it on the computer.
export const openSharedFolder = () => call("open_shared_folder");
// Tells what could not be copied, as a sentence.
export const onSharedProblem = (listener) => listen("shared-problem", ({ payload }) => listener(payload));
export const recordScreen = (id) => call("record_screen", { id });
export const stopRecording = () => call("stop_recording");
export const isFullscreen = () => call("is_fullscreen");
export const setFullscreen = (fullscreen) => call("set_fullscreen", { fullscreen });

const ROTATIONS = ["portrait", "landscape", "reversePortrait", "reverseLandscape"];

// Rust draws behind the page where the system allows it, and the page only
// learns how the picture looks. Null when the stream has ended.
export const drawScreen = (stream, known) => call("draw_screen", { stream, known });
// Glass behind the dock, as `{ x, y, width, height, radius }`. Fails where CSS does it.
export const placeGlass = (glass) => call("place_glass", { glass });
// Paints over what lies at these parts of the picture, each from 0 to 1. Fails where
// the page draws.
export const coverArrows = (covers) => call("cover_arrows", { covers });
export const placeScreen = (place) => call("place_screen", { place });

// Null when the stream has ended. A frame can come without a picture.
export async function nextFrame(stream) {
  const bytes = await call("next_frame", { stream });
  if (bytes.byteLength === 0) return null;
  const end = bytes.byteLength - 12;
  const numbers = new DataView(bytes, end);
  return {
    pixels: new Uint8ClampedArray(bytes, 0, end),
    width: numbers.getUint32(0, true),
    height: numbers.getUint32(4, true),
    rotation: ROTATIONS[numbers.getUint32(8, true)],
  };
}
