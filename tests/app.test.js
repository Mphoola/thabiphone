import { emit } from "@tauri-apps/api/event";
import { clearMocks, mockIPC, mockWindows } from "@tauri-apps/api/mocks";
import { flushPromises, mount } from "@vue/test-utils";
import { createPinia } from "pinia";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { createMemoryHistory, createRouter } from "vue-router";

import App from "../src/App.vue";
import { routes } from "../src/router.js";

const platformInfo = {
  osName: "macOS",
  osVersion: "26.1",
  architecture: "arm64",
  chip: "Apple M2",
  cpuCores: 8,
  totalMemoryBytes: 8 * 1024 ** 3,
  hypervisor: { name: "Hypervisor.framework (HVF)", available: true },
};

let answers;
let wrapper;

beforeEach(() => {
  document.head.innerHTML = '<meta name="color-scheme" content="light dark">';
  let saved = { theme: "system", startLastDevice: true, pauseWhenMinimized: false, continueAndroid: false, developerMode: false, ecoMode: true, sleepAfterMinutes: 10, sharedFolder: false };
  answers = {
    get_settings: () => saved,
    update_settings: (args) => (saved = args),
    get_notes: () => ({ on: false, apps: [] }),
    get_platform_info: () => platformInfo,
    get_engine_status: () => ({ state: "notInstalled" }),
    get_images: () => ({ installed: [], available: [], selected: null }),
    get_developer: () => ({ state: "off", name: null }),
    get_devices: () => ({ devices: [], choices: {} }),
  };
  mockWindows("main");
  mockIPC((command, args) => answers[command](args), { shouldMockEvents: true });
});

afterEach(async () => {
  wrapper.unmount();
  // The page lets go of its listeners.
  await flushPromises();
  clearMocks();
});

async function openApp(path) {
  const router = createRouter({ history: createMemoryHistory(), routes });
  await router.push(path);
  wrapper = mount(App, { global: { plugins: [createPinia(), router] } });
  await flushPromises();
}

const colorScheme = () => document.querySelector('meta[name="color-scheme"]').content;
const themeOption = (value) => wrapper.get(`input[value="${value}"]`);

test("starts on Devices and says that no engine is installed", async () => {
  await openApp("/");

  expect(wrapper.get("h1").text()).toBe("Devices");
  expect(wrapper.text()).toContain("No engine installed");
});

test("Devices explains missing hardware acceleration", async () => {
  answers.get_engine_status = () => ({
    state: "noAcceleration",
    name: "Android Emulator",
    version: "36.6.11",
  });
  await openApp("/devices");

  expect(wrapper.text()).toContain("hardware acceleration is not available");
});

test("the sidebar opens every page and marks the current one", async () => {
  await openApp("/");

  for (const page of ["Applications", "Android Images", "Settings", "Devices"]) {
    const link = wrapper.findAll("nav a").find((item) => item.text() === page);
    await link.trigger("click");
    await flushPromises();

    expect(wrapper.get("h1").text()).toBe(page);
    expect(wrapper.get('[aria-current="page"]').text()).toBe(page);
  }
});

test("shows and applies the theme that Rust stored", async () => {
  answers.get_settings = () => ({ theme: "dark" });
  await openApp("/settings");

  expect(themeOption("dark").element.checked).toBe(true);
  expect(colorScheme()).toBe("dark");
});

test("changing the theme applies it, and System follows the computer again", async () => {
  await openApp("/settings");

  await themeOption("light").setValue();
  await flushPromises();
  expect(colorScheme()).toBe("light");

  await themeOption("system").setValue();
  await flushPromises();
  expect(colorScheme()).toBe("light dark");
});

test("a theme that could not be saved is not shown as selected", async () => {
  answers.update_settings = () => Promise.reject({ code: "storage", message: "Disk is full" });
  await openApp("/settings");

  await themeOption("dark").setValue();
  await flushPromises();

  expect(wrapper.get('[role="alert"]').text()).toContain("Disk is full");
  expect(themeOption("system").element.checked).toBe(true);
  expect(themeOption("dark").element.checked).toBe(false);
  expect(colorScheme()).toBe("light dark");
});

test("switches are saved without losing the other settings", async () => {
  await openApp("/settings");
  await themeOption("dark").setValue();
  await flushPromises();
  const start = wrapper.get('input[name="startLastDevice"]');
  expect(start.element.checked).toBe(true);
  await start.setValue(false);
  await flushPromises();
  await wrapper.get('input[name="pauseWhenMinimized"]').setValue(true);
  await flushPromises();
  await wrapper.get('input[name="ecoMode"]').setValue(false);
  await flushPromises();
  await wrapper.get('select[name="sleepAfterMinutes"]').setValue("30");
  await flushPromises();
  await wrapper.get('input[name="sharedFolder"]').setValue(true);
  await flushPromises();

  expect(answers.get_settings()).toEqual({
    theme: "dark",
    startLastDevice: false,
    pauseWhenMinimized: true,
    continueAndroid: false,
    developerMode: false,
    ecoMode: false,
    sleepAfterMinutes: 30,
    sharedFolder: true,
  });
});

test("developer mode follows the phone and offers its name", async () => {
  await openApp("/settings");
  expect(wrapper.text()).not.toContain("Name of the phone");

  answers.get_developer = () => ({ state: "asking", name: "127.0.0.1:5587" });
  await wrapper.get('input[name="developerMode"]').setValue(true);
  await emit("developer-changed");
  await flushPromises();
  expect(answers.get_settings().developerMode).toBe(true);
  expect(wrapper.text()).toContain("Always allow from this computer");

  answers.get_developer = () => ({ state: "ready", name: "127.0.0.1:5587" });
  await emit("developer-changed");
  await flushPromises();
  expect(wrapper.text()).toContain("Your tools can use the phone now.");

  const writeText = vi.fn().mockResolvedValueOnce().mockRejectedValueOnce(new Error("denied"));
  vi.stubGlobal("navigator", { clipboard: { writeText } });
  const button = wrapper.get('button[aria-label="Copy the name of the phone"]');
  await button.trigger("click");
  await flushPromises();
  expect(writeText).toHaveBeenCalledWith("127.0.0.1:5587");
  expect(wrapper.text()).toContain("Copied");
  await button.trigger("click");
  await flushPromises();
  expect(wrapper.text()).toContain("Copy failed");
  vi.unstubAllGlobals();
});

test("diagnostics shows the values from Rust", async () => {
  await openApp("/settings");

  const text = wrapper.get("dl").text();
  for (const value of ["macOS 26.1", "Apple M2", "arm64", "8.0 GB", "Not installed"]) {
    expect(text).toContain(value);
  }
  expect(text).toMatch(/HVF\)\s*available/);
});

test("an unknown hypervisor state is called unknown", async () => {
  answers.get_platform_info = () => ({
    ...platformInfo,
    hypervisor: { name: "WHPX", available: null },
  });
  await openApp("/settings");

  expect(wrapper.get("dl").text()).toMatch(/WHPX\s*unknown/);
});

test("a platform failure is explained and does not hide the engine status", async () => {
  answers.get_platform_info = () => Promise.reject({ code: "platform", message: "No chip name" });
  await openApp("/settings");

  expect(wrapper.get('[role="alert"]').text()).toContain("No chip name");
  expect(wrapper.get("dl").text()).toContain("Not installed");
});
