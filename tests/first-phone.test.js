import { clearMocks, mockIPC, mockWindows } from "@tauri-apps/api/mocks";
import { flushPromises, mount } from "@vue/test-utils";
import { createPinia } from "pinia";
import { afterEach, beforeEach, expect, test } from "vitest";
import { createMemoryHistory, createRouter } from "vue-router";

import App from "../src/App.vue";
import { routes } from "../src/router.js";

const android = {
  id: "android-34",
  name: "Android 14",
  abi: "arm64-v8a",
  revision: "4",
  googleServices: false,
  playStore: false,
  downloadBytes: 705_000_000,
  receivedBytes: 0,
  neededBytes: 22_000_000_000,
  licenseUrl: "https://example.org/licence",
};

const playStore = {
  ...android,
  id: "android-34-play",
  googleServices: true,
  playStore: true,
  downloadBytes: 1_548_000_000,
  neededBytes: 24_000_000_000,
};
const FREE = 60_000_000_000;

globalThis.ResizeObserver = class {
  observe() {}
  disconnect() {}
};

let answers;
let calls;
let devices;
let router;
let wrapper;

beforeEach(() => {
  document.head.innerHTML = '<meta name="color-scheme" content="light dark">';
  calls = [];
  devices = [];
  const overview = () => structuredClone({ devices, choices: {}, last: null });
  answers = {
    get_settings: () => ({ theme: "system", startLastDevice: true }),
    get_platform_info: () => null,
    get_engine_status: () => ({ state: "ready", name: "ThabiPhone engine" }),
    is_fullscreen: () => false,
    get_images: () => ({ installed: [], available: [android], selected: null }),
    get_devices: overview,
    create_first_phone: () => {
      devices = [{ id: "one", name: "ThabiPhone", status: "stopped", resolution: "720p", size: [720, 1280], problem: null }];
      return "one";
    },
    start_device: () => {
      devices[0].status = "starting";
      return overview();
    },
  };
  mockWindows("phone");
  mockIPC(
    (command, args) => {
      calls.push(command);
      return answers[command]?.(args) ?? null;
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

async function open() {
  router = createRouter({ history: createMemoryHistory(), routes });
  await router.push("/first-phone");
  wrapper = mount(App, { attachTo: document.body, global: { plugins: [createPinia(), router] } });
  await flushPromises();
}

const count = (command) => calls.filter((name) => name === command).length;

test("creates and starts the phone without a question", async () => {
  await open();

  expect(router.currentRoute.value.path).toBe("/devices/one");
  expect(count("start_device")).toBe(1);
  expect(wrapper.text()).toContain("ThabiPhone");
});

function withoutAndroid(available, freeBytes = FREE) {
  answers.create_first_phone = () => Promise.reject({ code: "no_android", message: "No Android" });
  answers.get_images = () => ({ installed: [], available, selected: null, freeBytes });
}
const buttons = () => wrapper.findAll("main button").map((button) => button.text());

test("offers the Android with the Play Store first, and starts afterwards", async () => {
  const create = answers.create_first_phone;
  let chosen;
  withoutAndroid([android, playStore]);
  answers.download_image = ({ id }) => {
    chosen = id;
    answers.create_first_phone = create;
    return { installed: [], available: [], selected: null, freeBytes: FREE };
  };
  await open();

  expect(buttons()).toEqual([
    "Download Android 14 with the Play Store (1.5 GB)",
    "Download Android 14 without the Play Store (705 MB)",
  ]);
  expect(wrapper.text()).toContain("need 24.0 GB of free space, and 60.0 GB are free.");
  expect(wrapper.text()).toContain("Android comes from Google and is not part of ThabiPhone.");
  expect(wrapper.text()).toContain(android.licenseUrl);
  expect(count("download_image")).toBe(0);

  await wrapper.get("main button.primary").trigger("click");
  await flushPromises();
  expect(chosen).toBe(playStore.id);
  expect(router.currentRoute.value.path).toBe("/devices/one");
});

test("says how much space is missing before anything is downloaded", async () => {
  withoutAndroid([android, playStore], 23_000_000_000);
  await open();

  expect(wrapper.get('[role="alert"]').text()).toMatch(/need 24\.0 GB,\s+and 23\.0 GB are free/);
  const [first, second] = wrapper.findAll("main button");
  expect(first.element.disabled).toBe(true);
  // The smaller one still fits.
  expect(second.element.disabled).toBe(false);

  withoutAndroid([android, playStore]);
  await wrapper.findAll("main button")[2].trigger("click");
  await flushPromises();
  expect(wrapper.get("main button").element.disabled).toBe(false);
  expect(count("download_image")).toBe(0);
});

test("does not refuse when the free space is unknown", async () => {
  withoutAndroid([playStore], null);
  await open();
  expect(wrapper.get("main button").element.disabled).toBe(false);
});

test("continues an interrupted download, or only installs a finished one", async () => {
  withoutAndroid([
    { ...playStore, receivedBytes: 548_000_000 },
    { ...android, receivedBytes: android.downloadBytes },
  ]);
  await open();

  expect(buttons()).toEqual([
    "Continue Android 14 with the Play Store (1.0 GB)",
    "Install Android 14 without the Play Store",
  ]);
  expect(count("download_image")).toBe(0);
});

test("shows what is missing and tries again", async () => {
  const create = answers.create_first_phone;
  answers.create_first_phone = () =>
    Promise.reject({ code: "not_enough_space", message: "Not enough free disk space: 10 MB needed" });
  await open();
  expect(wrapper.get("h2").text()).toBe("Not enough free space");
  expect(wrapper.text()).toContain("10 MB needed");
  expect(count("start_device")).toBe(0);

  answers.create_first_phone = create;
  await wrapper.get("button").trigger("click");
  await flushPromises();
  expect(router.currentRoute.value.path).toBe("/devices/one");
});
