import { clearMocks, mockIPC, mockWindows } from "@tauri-apps/api/mocks";
import { emit } from "@tauri-apps/api/event";
import { flushPromises, mount } from "@vue/test-utils";
import { createPinia } from "pinia";
import { afterEach, beforeEach, expect, test } from "vitest";
import { createMemoryHistory, createRouter } from "vue-router";

import App from "../src/App.vue";
import { routes } from "../src/router.js";

const device = { id: "one", name: "My phone", resolution: "720p", size: [720, 1280], status: "running", android: "Android 14" };
const calculator = {
  package: "org.fossify.math",
  name: "Calculator",
  version: "1.3.0",
  versionCode: 9,
  minimumApi: 26,
  targetApi: 36,
};
const file = {
  ...calculator,
  version: "1.4.0",
  versionCode: 10,
  fileName: "math.apk",
  bytes: 7_000_000,
  abis: ["arm64-v8a"],
};

// jsdom does not implement dialogs, nor the buttons of method="dialog".
HTMLDialogElement.prototype.showModal = function () {
  this.open = true;
};
HTMLDialogElement.prototype.close = function () {
  this.open = false;
  this.dispatchEvent(new Event("close"));
};
document.addEventListener("submit", (event) => {
  const dialog = event.target.closest("dialog");
  if (!dialog) return;
  event.preventDefault();
  dialog.returnValue = event.submitter.value;
  dialog.close();
});
globalThis.ResizeObserver = class {
  observe() {}
  disconnect() {}
};

let answers;
let calls;
let status;
let apps;
let events;
let router;
let wrapper;

beforeEach(() => {
  document.head.innerHTML = '<meta name="color-scheme" content="light dark">';
  calls = [];
  status = "running";
  apps = [calculator];
  events = [];
  answers = {
    get_developer: () => ({ state: "off", name: null }),
    get_settings: () => ({ theme: "system", startLastDevice: false }),
    get_platform_info: () => null,
    get_engine_status: () => ({ state: "ready", name: "Android Emulator" }),
    get_devices: () => ({ devices: [{ ...device, status }], choices: {}, last: null }),
    get_images: () => ({ installed: [], available: [], selected: null }),
    get_applications: () => structuredClone(apps),
    get_history: () => events,
    choose_apk: () => file,
    install_apk: () => {
      const { fileName, bytes, abis, ...app } = file;
      apps = [app];
      return app;
    },
    open_application: () => null,
    uninstall_application: () => (apps = []),
    show_phone: () => null,
    shape_phone: () => null,
    is_fullscreen: () => false,
    prepare_desktop: () => null,
    is_keyboard_shown: () => false,
    show_keyboard: () => null,
    open_screen: () => new Promise(() => {}),
    close_screen: () => null,
    get_connection: () => ({
      adb: "/sdk/platform-tools/adb",
      adbVersion: "36.0.0",
      serial: "emulator-5554",
      internet: "works",
      ports: [],
    }),
    add_port: ({ port }) => [port],
    remove_port: () => [],
  };
  mockWindows("main");
  mockIPC(
    (command, args) => {
      calls.push([command, args]);
      return answers[command](args);
    },
    { shouldMockEvents: true },
  );
});

afterEach(async () => {
  wrapper.unmount();
  // The page lets go of its listeners.
  await flushPromises();
  clearMocks();
});

async function openPage(path = "/applications") {
  router = createRouter({ history: createMemoryHistory(), routes });
  await router.push(path);
  wrapper = mount(App, { attachTo: document.body, global: { plugins: [createPinia(), router] } });
  await flushPromises();
}

const reject = (code, message) => () => Promise.reject({ code, message });
const called = (command) => calls.filter(([name]) => name === command).map(([, args]) => args);

function button(text) {
  const visible = (item) => {
    const dialog = item.element.closest("dialog");
    return !dialog || dialog.open;
  };
  return wrapper.findAll("button").filter((item) => item.text() === text && visible(item)).at(-1);
}

async function press(text) {
  button(text).element.click();
  await flushPromises();
}

test("without a running device, the page says what to do", async () => {
  status = "starting";
  await openPage();

  expect(wrapper.text()).toContain("No running device");
  expect(button("Install app")).toBeUndefined();
  expect(called("get_applications")).toEqual([]);
});

test("an app is replaced only after the person has seen what the file is", async () => {
  await openPage();
  expect(wrapper.text()).toContain("org.fossify.math, version 1.3.0");
  await press("Install app");

  const dialog = wrapper.get("dialog[open]").text();
  for (const text of ["Replace Calculator?", "math.apk, 7 MB", "version 1.4.0", "version 1.3.0", "Android 8.0 or later", "can be unsafe"]) {
    expect(dialog).toContain(text);
  }
  expect(called("install_apk")).toEqual([]);
  await press("Replace");

  expect(called("install_apk")[0].id).toBe("one");
  expect(wrapper.text()).toContain("Calculator is installed.");
  expect(wrapper.text()).toContain("org.fossify.math, version 1.4.0");
  await press("Open Calculator");
  expect(called("open_application")).toEqual([{ id: "one", package: "org.fossify.math" }]);
  expect(called("show_phone")).toEqual([{ id: "one" }]);
});

test("nothing happens when no file is chosen or the installation is cancelled", async () => {
  answers.choose_apk = () => null;
  await openPage();
  await press("Install app");
  expect(wrapper.find("dialog[open]").exists()).toBe(false);

  answers.choose_apk = () => file;
  await press("Install app");
  await press("Cancel");
  expect(called("install_apk")).toEqual([]);
});

test("progress shows real bytes, and a refusal shows the reason", async () => {
  let finish;
  let progress;
  answers.install_apk = (args) => {
    progress = args.progress;
    return new Promise((_, refuse) => (finish = refuse));
  };
  await openPage();
  await press("Install app");
  await press("Replace");
  progress.onmessage({ step: "copying", done: 3_000_000, total: 7_000_000 });
  await flushPromises();
  expect(wrapper.text()).toContain("Copying Calculator: 3 MB of 7 MB");
  expect(wrapper.get("progress").attributes("value")).toBe("3000000");
  expect(button("Install app").element.disabled).toBe(true);
  progress.onmessage({ step: "installing" });
  await flushPromises();
  expect(wrapper.get("progress").attributes("value")).toBeUndefined();

  finish({ code: "app_not_installed", message: "A newer version is installed already." });
  await flushPromises();
  expect(wrapper.get('[role="alert"]').text()).toContain("A newer version is installed already.");
  expect(wrapper.find("progress").exists()).toBe(false);
  expect(wrapper.text()).not.toContain("Calculator is installed.");
});

test("an app is uninstalled after a confirmation", async () => {
  await openPage();
  await press("Uninstall");
  expect(wrapper.get("dialog[open]").text()).toContain("deletes the app's data");
  expect(called("uninstall_application")).toEqual([]);
  await press("Uninstall");

  expect(called("uninstall_application")).toEqual([{ id: "one", package: "org.fossify.math" }]);
  expect(wrapper.text()).toContain("No apps installed");
});

test("an app that cannot open keeps the page and explains why", async () => {
  answers.open_application = reject("app_cannot_open", "This app has nothing to open.");
  await openPage();
  await press("Open");

  expect(called("show_phone")).toEqual([]);
  expect(wrapper.get('[role="alert"]').text()).toContain("This app has nothing to open.");
});

test("settings show the connection and connect ports", async () => {
  await openPage("/settings");
  expect(wrapper.text()).toContain("emulator-5554");
  expect(wrapper.text()).toContain("Works");

  await wrapper.get('[name="direction"]').setValue("toComputer");
  await wrapper.get('[name="computer"]').setValue("5173");
  await wrapper.get('[name="android"]').setValue("3000");
  await wrapper.get('[name="android"]').element.form.requestSubmit();
  await flushPromises();

  const port = { direction: "toComputer", computer: 5173, android: 3000 };
  expect(called("add_port")).toEqual([{ id: "one", port }]);
  expect(wrapper.text()).toContain("localhost:3000 in Android reaches port 5173 on this computer");
  await press("Remove");
  expect(called("remove_port")).toEqual([{ id: "one", port }]);
  expect(wrapper.find('[aria-label="Connected ports"]').exists()).toBe(false);
});

async function drop(payload) {
  await emit("dragging", true);
  await flushPromises();
  expect(wrapper.text()).toContain("Drop an app to install it");
  await emit("dragging", false);
  await emit("dropped", payload);
  await flushPromises();
  expect(wrapper.text()).not.toContain("Drop an app to install it");
}

test("a dropped APK is shown first, and the phone tells when it is installed", async () => {
  await openPage("/devices/one");
  await drop({ file, error: null });
  expect(wrapper.get("dialog[open]").text()).toContain("Replace Calculator?");
  expect(called("install_apk")).toEqual([]);
  await press("Replace");

  expect(called("install_apk")[0].id).toBe("one");
  expect(wrapper.text()).toContain("Calculator is installed.");
  await press("Open Calculator");
  expect(called("open_application")).toEqual([{ id: "one", package: "org.fossify.math" }]);
  expect(wrapper.text()).not.toContain("Calculator is installed.");
});

test("a file dropped on another page leads to the installation", async () => {
  await openPage("/settings");
  await drop({ file, error: null });
  await press("Replace");

  expect(router.currentRoute.value.path).toBe("/applications");
  expect(wrapper.text()).toContain("Calculator is installed.");
});

test("a dropped file that cannot be installed is explained", async () => {
  await openPage("/devices/one");
  await drop({ file: null, error: { code: "invalid_apk", message: "This is not an APK file." } });
  expect(wrapper.get("dialog[open]").text()).toContain("This is not an APK file.");
  await press("Close");
  wrapper.unmount();

  status = "stopped";
  await openPage("/devices");
  await drop({ file, error: null });
  expect(wrapper.get("dialog[open]").text()).toContain("Android must be running first");
  expect(called("install_apk")).toEqual([]);
});

test("other dropped files are copied, with progress and a result for each", async () => {
  let finish;
  let progress;
  answers.send_files = (args) => {
    progress = args.progress;
    return new Promise((resolve) => (finish = resolve));
  };
  await openPage("/devices/one");
  await drop({ files: [{ name: "photo.jpg", bytes: 4_000_000 }] });
  expect(wrapper.find("dialog[open]").exists()).toBe(false);
  expect(called("send_files")[0].id).toBe("one");

  progress.onmessage({ name: "photo.jpg", done: 1_000_000, total: 4_000_000 });
  await flushPromises();
  expect(wrapper.text()).toContain("Copying photo.jpg: 1 MB of 4 MB");
  expect(wrapper.get("progress").attributes("value")).toBe("1000000");

  finish({ copied: ["photo (1).jpg", "notes.txt"], failed: [{ name: "film.mp4", reason: "No space left" }] });
  await flushPromises();
  expect(wrapper.find("progress").exists()).toBe(false);
  expect(wrapper.text()).toContain("2 files are in the phone's Download folder");
  expect(wrapper.text()).toContain("film.mp4 was not copied. No space left");
  await press("Close");
  expect(wrapper.text()).not.toContain("Download folder");
});

test("one copied file is named as it is on the phone, and a problem is explained", async () => {
  answers.send_files = () => ({ copied: ["photo (1).jpg"], failed: [] });
  await openPage("/devices/one");
  await drop({ files: [{ name: "photo.jpg", bytes: 4 }] });
  expect(wrapper.text()).toContain("photo (1).jpg is in the phone's Download folder");

  answers.send_files = reject("install_busy", "Something else is being installed or copied.");
  await drop({ files: [{ name: "photo.jpg", bytes: 4 }] });
  expect(wrapper.get('[role="alert"]').text()).toContain("Something else is being installed or copied.");
  expect(wrapper.text()).not.toContain("photo (1).jpg");
});

test("the list follows what the other window installs", async () => {
  await openPage();
  apps = [{ ...calculator, version: "9.9" }];
  await emit("applications-changed");
  await flushPromises();
  expect(wrapper.text()).toContain("version 9.9");
});

test("an app shows its own icon, or its first letter", async () => {
  const icon = "data:image/png;base64,AA==";
  apps = [{ ...calculator, icon }, { ...calculator, package: "org.notes", name: "notes", icon: null }];
  await openPage();
  const [first, second] = wrapper.findAll("main ul li");
  expect(first.get("img").attributes("src")).toBe(icon);
  expect(second.find("img").exists()).toBe(false);
  expect(second.get("span").text()).toBe("n");
});

test("the history tells what was installed and removed", async () => {
  const event = { package: calculator.package, name: "Calculator", version: "1.3.0", versionCode: 9 };
  events = [
    { ...event, id: 2, action: "removed", time: 1_766_474_400 },
    { ...event, id: 1, action: "installed", time: 1_766_470_800 },
  ];
  await openPage();
  const lines = wrapper.findAll("details li").map((item) => item.get("span").text());
  expect(lines).toEqual(["Uninstalled Calculator, version 1.3.0", "Installed Calculator, version 1.3.0"]);
  expect(wrapper.get("time").attributes("datetime")).toBe("2025-12-23T07:20:00.000Z");
});
