import { emit } from "@tauri-apps/api/event";
import { clearMocks, mockIPC, mockWindows } from "@tauri-apps/api/mocks";
import { flushPromises, mount } from "@vue/test-utils";
import { createPinia } from "pinia";
import { afterEach, beforeEach, expect, test } from "vitest";
import { createMemoryHistory, createRouter } from "vue-router";

import App from "../src/App.vue";
import { routes } from "../src/router.js";

const image = {
  api: 34,
  id: "android-34",
  name: "Android 14",
  abi: "arm64-v8a",
  googleServices: true,
  minimumMemoryMb: 1536,
  problem: null,
};
const bigImage = { ...image, api: 37, id: "android-37", name: "Android 17", minimumMemoryMb: 4096 };
const playImage = { ...bigImage, id: "android-37-play", playStore: true };
const device = {
  id: "one",
  name: "My phone",
  imageId: "android-34",
  memoryMb: 2048,
  cpuCores: 2,
  storageMb: 8192,
  resolution: "720p",
  size: [720, 1280],
  frameRate: 30,
  vulkan: false,
  camera: false,
  microphone: false,
  status: "stopped",
  android: "Android 14",
  abi: "arm64-v8a",
  problem: null,
};
const choices = {
  memoryMb: [1536, 2048, 3072, 4096],
  cpuCores: [1, 2, 4],
  storageMb: [8192, 16384],
  fittingStorageMb: [8192, 16384],
  resolutions: ["720p", "1080p", "desktop"],
  frameRates: [30, 60],
  defaults: {
    memoryMb: 2048, cpuCores: 2, storageMb: 8192, resolution: "desktop", frameRate: 30, vulkan: false, camera: false, microphone: false,
  },
};

// jsdom does not implement dialogs. ConfirmDialog also needs a browser's
// answer to the buttons of a form with method="dialog".
HTMLDialogElement.prototype.showModal = function () {
  this.open = true;
};
HTMLDialogElement.prototype.close = function () {
  this.open = false;
  this.dispatchEvent(new Event("close"));
};
document.addEventListener("submit", (event) => {
  event.preventDefault();
  const dialog = event.target.closest("dialog");
  dialog.returnValue = event.submitter.value;
  dialog.close();
});

globalThis.ResizeObserver = class {
  observe() {}
  disconnect() {}
};

let answers;
let calls;
let devices;
let wrapper;

beforeEach(() => {
  document.head.innerHTML = '<meta name="color-scheme" content="light dark">';
  calls = [];
  devices = [{ ...device }];
  const overview = () => structuredClone({ devices, choices });
  const becomes = (status) => () => {
    devices[0].status = status;
    return overview();
  };
  answers = {
    get_settings: () => ({ theme: "system", startLastDevice: true }),
    is_fullscreen: () => false,
    open_screen: () => new Promise(() => {}),
    close_screen: () => null,
    get_platform_info: () => null,
    get_engine_status: () => ({ state: "ready", name: "Android Emulator" }),
    get_images: () => ({ installed: [image, bigImage], available: [], selected: "android-34" }),
    get_devices: overview,
    create_device: (args) => {
      devices.push({ ...device, id: "two", ...args.device });
      return overview();
    },
    update_device: overview,
    delete_device: () => {
      devices = [];
      return overview();
    },
    start_device: becomes("starting"),
    stop_device: becomes("stopped"),
    restart_device: becomes("starting"),
    force_quit: () => null,
    get_usage: () => new Promise(() => {}),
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

afterEach(() => {
  wrapper.unmount();
  clearMocks();
});

let router;

async function openPage() {
  router = createRouter({ history: createMemoryHistory(), routes });
  await router.push("/devices");
  wrapper = mount(App, { attachTo: document.body, global: { plugins: [createPinia(), router] } });
  await flushPromises();
}

const visible = (item) => {
  const dialog = item.element.closest("dialog");
  return !dialog || dialog.open;
};
const buttons = (text) => wrapper.findAll("button").filter((item) => item.text() === text && visible(item));
const status = () => wrapper.get(".status").text();
const called = (command) => calls.filter(([name]) => name === command).map(([, args]) => args);

async function press(text) {
  await buttons(text).at(-1).trigger("click");
  await flushPromises();
}

async function submit() {
  await wrapper.get("dialog[open] form").trigger("submit");
  await flushPromises();
}

test("lists a device with what the brief asks for", async () => {
  await openPage();

  const text = wrapper.get(".device").text();
  for (const part of ["My phone", "Android 14, arm64-v8a", "2 GB memory", "2 cores", "720p at 30 FPS"]) {
    expect(text).toContain(part);
  }
  expect(status()).toBe("Stopped");
});

test("creates a device with the recommended values", async () => {
  await openPage();
  await press("Create device");
  await wrapper.get('input[name="name"]').setValue("Second");
  await submit();

  expect(called("create_device")).toEqual([
    { device: { name: "Second", imageId: "android-34", ...choices.defaults } },
  ]);
  expect(wrapper.find("dialog[open]").exists()).toBe(false);
  expect(wrapper.findAll(".device")).toHaveLength(2);
});

test("a device needs a name", async () => {
  await openPage();
  await press("Create device");
  await submit();

  const name = wrapper.get('input[name="name"]');
  expect(called("create_device")).toEqual([]);
  expect(name.attributes("aria-invalid")).toBe("true");
  expect(document.activeElement).toBe(name.element);
});

test("an image that needs more memory raises the memory", async () => {
  await openPage();
  await press("Create device");
  await wrapper.get('select[name="image"]').setValue("android-37");
  await wrapper.get('input[name="name"]').setValue("Big");
  await submit();

  expect(called("create_device")[0].device.memoryMb).toBe(4096);
});

test("a new device is a desktop, but a phone where Android cannot be one", async () => {
  await openPage();
  await press("Create device");
  const choice = (name) => wrapper.get(`dialog[open] input[type="radio"][value="${name}"]`).element;
  expect(choice("desktop").checked).toBe(true);

  await wrapper.get('select[name="image"]').setValue("android-37");
  await flushPromises();
  expect(choice("720p").checked).toBe(true);
  expect(choice("desktop").disabled).toBe(true);
  await wrapper.get('input[name="name"]').setValue("Big");
  await submit();
  expect(called("create_device")[0].device.resolution).toBe("720p");

  await press("Create device");
  await wrapper.get('select[name="image"]').setValue("android-34");
  await flushPromises();
  expect(choice("desktop").checked).toBe(true);
});

test("a phone stays a phone while it is edited", async () => {
  await openPage();
  await press("Edit");
  await submit();
  expect(called("update_device")[0].settings.resolution).toBe("720p");
});

test("offers only storage that fits on this computer", async () => {
  answers.get_devices = () => ({ devices, choices: { ...choices, fittingStorageMb: [8192] }, last: null });
  await openPage();
  await press("Create device");

  const size = (megabytes) => wrapper.get(`input[type="radio"][value="${megabytes}"]`);
  expect(size(8192).element.disabled).toBe(false);
  expect(size(16384).element.disabled).toBe(true);
  expect(wrapper.get("dialog[open]").text()).toContain("too little free space for the larger sizes");
});

test("says when no new device fits on this computer", async () => {
  answers.get_devices = () => ({ devices, choices: { ...choices, fittingStorageMb: [] }, last: null });
  await openPage();
  await press("Create device");

  expect(wrapper.get("dialog[open]").text()).toContain("too little free space for a new device");
  expect(wrapper.get('dialog[open] button[type="submit"]').element.disabled).toBe(true);
});

test("a device that the engine refuses can be deleted but not started", async () => {
  devices[0].problem = "This phone was made with a newer engine.";
  await openPage();

  expect(wrapper.get(".device").text()).toContain("newer engine");
  expect(buttons("Start")[0].element.disabled).toBe(true);
  expect(buttons("Delete")[0].element.disabled).toBe(false);
});

test("a refused device stays in the form with the reason", async () => {
  answers.create_device = () => Promise.reject({ code: "storage", message: "Disk is full" });
  await openPage();
  await press("Create device");
  await wrapper.get('input[name="name"]').setValue("Second");
  await submit();

  expect(wrapper.get("dialog[open]").text()).toContain("Disk is full");
  expect(wrapper.get('input[name="name"]').element.value).toBe("Second");
});

test("edits only what can be changed", async () => {
  await openPage();
  await press("Edit");
  expect(wrapper.find('select[name="image"]').exists()).toBe(false);
  await wrapper.get('input[type="radio"][value="1080p"]').setValue();
  await wrapper.get('input[name="vulkan"]').setValue(true);
  expect(wrapper.get("dialog[open]").text()).toContain("After a change, Android starts from the beginning once");
  await wrapper.get('input[name="microphone"]').setValue(true);
  await submit();

  expect(called("update_device")).toEqual([
    {
      id: "one",
      settings: {
        name: "My phone",
        memoryMb: 2048,
        cpuCores: 2,
        resolution: "1080p",
        frameRate: 30,
        vulkan: true,
        camera: false,
        microphone: true,
      },
    },
  ]);
});

test("follows Android from start to running through events", async () => {
  await openPage();
  await press("Start");
  expect(calls.filter(([name]) => name === "show_phone")).toEqual([["show_phone", { id: "one" }]]);
  expect(status()).toBe("Starting");

  devices[0].status = "running";
  await emit("devices-changed");
  await flushPromises();
  expect(status()).toBe("Running");
  expect(buttons("Delete")).toHaveLength(0);
});

test("shows that Android is shutting down until it has ended", async () => {
  devices[0].status = "running";
  const stop = answers.stop_device;
  let finish;
  answers.stop_device = () => new Promise((resolve) => (finish = () => resolve(stop())));
  await openPage();
  await press("Stop");

  expect(status()).toBe("Shutting down");
  expect(buttons("Stop")[0].element.disabled).toBe(true);

  finish();
  await flushPromises();
  expect(status()).toBe("Stopped");
});

test("offers to force a device that does not shut down", async () => {
  devices[0].status = "running";
  const stop = answers.stop_device;
  answers.stop_device = (args) =>
    args.force ? stop() : Promise.reject({ code: "engine", message: "Android did not react" });
  await openPage();
  expect(buttons("Force stop")).toHaveLength(0);
  await press("Stop");

  expect(wrapper.get('[role="alert"]').text()).toContain("Android did not react");
  await press("Force stop");
  await press("Force stop");

  expect(called("stop_device").at(-1)).toEqual({ id: "one", force: true });
  expect(status()).toBe("Stopped");
});

test("deletes a device only after a confirmation", async () => {
  await openPage();
  await press("Delete");
  await press("Cancel");
  expect(called("delete_device")).toEqual([]);

  await press("Delete");
  await press("Delete");
  expect(called("delete_device")).toEqual([{ id: "one" }]);
  expect(wrapper.text()).toContain("No devices");
});

test("without an image it leads to the images page", async () => {
  devices = [];
  answers.get_images = () => ({ installed: [], available: [], selected: null });
  await openPage();

  expect(buttons("Create device")).toHaveLength(0);
  expect(wrapper.get("main a").attributes("href")).toBe("/images");
});

test("quitting waits for Android and can be forced when that fails", async () => {
  await openPage();
  await emit("quitting");
  await flushPromises();
  expect(wrapper.get("dialog[open]").text()).toBe("ThabiPhoneClosing");

  await emit("quit-failed", { code: "engine", message: "Android did not react" });
  await flushPromises();
  expect(wrapper.get("dialog[open]").text()).toContain("Android did not react");
  await press("Close anyway");
  expect(called("force_quit")).toHaveLength(1);
});

test("the lightest image is suggested, and other memory is explained", async () => {
  const get = answers.get_images;
  answers.get_images = () => ({ ...get(), installed: [bigImage, image], selected: null });
  devices[0].storageBytes = 2.7e9;
  await openPage();
  expect(wrapper.get(".device").text()).toContain("2.7 GB on disk");

  await press("Create device");
  const form = wrapper.get("dialog[open] form");
  expect(form.get("select").element.value).toBe("android-34");
  expect(form.text()).not.toContain("recommended");
  expect(form.text()).not.toContain("closes apps");

  await form.get('input[value="1536"]').setValue(true);
  expect(form.text()).toContain("Android closes apps in the background sooner.");

  await form.get("select").setValue("android-37");
  expect(form.text()).toContain("2 GB is recommended, but this Android image needs at least 4 GB.");
});

test("an image with the Play Store is suggested with the memory it needs", async () => {
  const get = answers.get_images;
  answers.get_images = () => ({ ...get(), installed: [image, bigImage, playImage], selected: null });
  devices[0].playStore = true;
  await openPage();
  expect(wrapper.get(".device").text()).toContain("Android 14 with Play Store, arm64-v8a");

  await press("Create device");
  const form = wrapper.get("dialog[open] form");
  expect(form.get("select").element.value).toBe("android-37-play");
  expect(form.get("select").element.selectedOptions[0].text).toContain("Play Store");
  expect(form.text()).toContain("this Android image needs at least 4 GB");
  await wrapper.get('input[name="name"]').setValue("Play");
  await submit();
  expect(called("create_device")[0].device).toMatchObject({ imageId: "android-37-play", memoryMb: 4096 });
});

test("of several images with the Play Store, the lightest is suggested with the reason", async () => {
  const get = answers.get_images;
  const light = { ...image, id: "android-34-play", playStore: true };
  answers.get_images = () => ({ ...get(), installed: [playImage, light, image], selected: null });
  await openPage();
  await press("Create device");
  const form = wrapper.get("dialog[open] form");
  expect(form.get("select").element.value).toBe("android-34-play");
  expect(form.text()).toContain("it has the Play Store and needs less memory than Android 17.");

  await form.get("select").setValue("android-37-play");
  expect(form.text()).not.toContain("Recommended:");
});

test("the Play Store is not suggested when this computer is too small for it", async () => {
  const get = answers.get_images;
  answers.get_images = () => ({ ...get(), installed: [playImage, image], selected: null });
  answers.get_devices = () => ({ devices, choices: { ...choices, memoryMb: [1536, 2048] }, last: null });
  await openPage();
  await press("Create device");

  expect(wrapper.get("dialog[open] select").element.value).toBe("android-34");
});
