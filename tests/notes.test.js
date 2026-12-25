import { clearMocks, mockIPC, mockWindows } from "@tauri-apps/api/mocks";
import { flushPromises, mount } from "@vue/test-utils";
import { createPinia, setActivePinia } from "pinia";
import { afterEach, beforeEach, expect, test } from "vitest";

import NotificationChoice from "../src/components/settings/NotificationChoice.vue";
import { useDevicesStore } from "../src/stores/devices.js";

const chat = { package: "org.chat", activity: ".Main", name: "Chat", icon: "", desktop: false, dock: null };
const mail = { ...chat, package: "org.mail", name: "A mail" };

let saved;
let answers;
let calls;
let wrapper;

beforeEach(() => {
  saved = { on: false, apps: [] };
  calls = [];
  answers = {
    get_notes: () => saved,
    choose_notes: (args) => (saved = args),
    get_launchables: () => [chat, mail],
  };
  mockWindows("main");
  mockIPC((command, args) => {
    calls.push(command);
    return answers[command](args);
  });
});

afterEach(() => {
  wrapper.unmount();
  clearMocks();
});

async function open(resolution = "desktop") {
  const pinia = createPinia();
  setActivePinia(pinia);
  useDevicesStore().overview = { devices: resolution ? [{ id: "one", status: "running", resolution }] : [] };
  wrapper = mount(NotificationChoice, { global: { plugins: [pinia] } });
  await flushPromises();
}

const main = () => wrapper.get('input[name="notifications"]');
const app = (name) => wrapper.get(`input[value="${name}"]`);

test("notifications are off and ask Android nothing", async () => {
  await open();

  expect(main().element.checked).toBe(false);
  expect(wrapper.text()).toContain("can then read Android's notifications");
  expect(wrapper.text()).toContain("Android does not pause");
  expect(calls).toEqual(["get_notes"]);
});

test("the person switches them on and chooses the apps", async () => {
  await open();
  await main().setValue(true);
  await flushPromises();
  expect(saved).toEqual({ on: true, apps: [] });
  expect(wrapper.findAll("fieldset label").map((label) => label.text())).toEqual(["A A mail", "C Chat"]);

  await app("org.chat").setValue(true);
  await flushPromises();
  await app("org.mail").setValue(true);
  await flushPromises();
  await app("org.chat").setValue(false);
  await flushPromises();
  expect(saved).toEqual({ on: true, apps: ["org.mail"] });

  await main().setValue(false);
  await flushPromises();
  expect(saved).toEqual({ on: false, apps: ["org.mail"] });
  expect(wrapper.find("fieldset").exists()).toBe(false);
});

test("the switch goes back when macOS refuses", async () => {
  answers.choose_notes = () => Promise.reject({ code: "notifications", message: "macOS does not let ThabiPhone" });
  await open();
  await main().setValue(true);
  await flushPromises();

  expect(main().element.checked).toBe(false);
  expect(wrapper.get('[role="alert"]').text()).toContain("macOS does not let ThabiPhone");
});

test("only a desktop that runs has apps to choose", async () => {
  saved = { on: true, apps: ["org.chat"] };
  await open("1080p");

  expect(wrapper.get('[role="status"]').text()).toContain("Start a phone with the desktop screen");
  expect(calls).toEqual(["get_notes"]);
});
