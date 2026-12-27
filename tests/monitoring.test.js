import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { mount } from "@vue/test-utils";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

import ResourceMeter from "../src/components/desktop/ResourceMeter.vue";
import ResourceMonitor from "../src/components/monitoring/ResourceMonitor.vue";

const GB = 1024 ** 3;
const phone = { cpuPercent: 12.4, memoryUsedBytes: 1.2e9, memoryTotalBytes: 2e9 };
const computer = { cpuPercent: 187.6, cores: 8, memoryBytes: 2.9 * GB };
const usage = { phone, computer, storageBytes: 1_500_000_000 };

let answer;
let calls;
let wrapper;

beforeEach(() => {
  vi.useFakeTimers();
  calls = 0;
  answer = () => usage;
  mockIPC(() => {
    calls += 1;
    return answer();
  });
});

afterEach(() => {
  wrapper.unmount();
  clearMocks();
  vi.useRealTimers();
});

async function open() {
  wrapper = mount(ResourceMonitor, { props: { device: { id: "one", name: "My phone" } } });
  await vi.advanceTimersByTimeAsync(0);
}

const values = (display) => display.findAll("dd").map((value) => value.text());

test("keeps the phone apart from the computer, and shows no guess", async () => {
  answer = () => ({ ...usage, phone: null, computer: { ...computer, cpuPercent: null } });
  await open();
  expect(values(wrapper)).toEqual(["–", "–", "–", "2.9 GB", "1.5 GB"]);

  answer = () => usage;
  await vi.advanceTimersByTimeAsync(700);
  expect(values(wrapper)).toEqual(["12%", "60%", "188%", "2.9 GB", "1.5 GB"]);
  expect(wrapper.text()).toContain("1.2 of 2.0 GB");
  expect(wrapper.text()).toContain("100% is one of 8 cores");
});

test("measures only while it can be seen", async () => {
  const hidden = vi.spyOn(document, "hidden", "get").mockReturnValue(true);
  await open();
  await vi.advanceTimersByTimeAsync(10_000);
  expect(calls).toBe(0);

  hidden.mockReturnValue(false);
  document.dispatchEvent(new Event("visibilitychange"));
  await vi.advanceTimersByTimeAsync(3000);
  expect(calls).toBe(2);
  hidden.mockRestore();

  wrapper.unmount();
  await vi.advanceTimersByTimeAsync(10_000);
  expect(calls).toBe(2);
});

test("a failed reading replaces the old values", async () => {
  await open();
  answer = () => Promise.reject({ code: "device_not_running", message: "The device is not running." });
  await vi.advanceTimersByTimeAsync(3000);
  expect(wrapper.get('[role="alert"]').text()).toBe("The device is not running.");
  expect(wrapper.find("dl").exists()).toBe(false);
});

test("the bar of a desktop names the same reading in the same way", async () => {
  await open();
  const bar = mount(ResourceMeter, { props: { id: "one", ready: true } });
  await vi.advanceTimersByTimeAsync(0);
  expect(values(bar)).toEqual(["12%", "60%"]);
  expect(values(wrapper).slice(0, 2)).toEqual(values(bar));
  expect(bar.get("dl").attributes("title")).toBe(
    "Phone: 1.2 of 2.0 GB in use. On this computer: 2.9 GB.",
  );
  bar.unmount();
});
