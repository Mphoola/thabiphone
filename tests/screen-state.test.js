import { mount } from "@vue/test-utils";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

import ScreenState from "../src/components/screen/ScreenState.vue";

const props = { missing: false, pictured: false, dark: false, known: true, locked: false };

beforeEach(() => vi.useFakeTimers());
afterEach(() => vi.useRealTimers());

test("a slower way to draw is not hidden", async () => {
  const device = { name: "ThabiPhone", processorDraws: true };
  const wrapper = mount(ScreenState, { props: { ...props, device, status: "starting" } });
  await vi.advanceTimersByTimeAsync(13_000);
  expect(wrapper.text()).toContain("graphics chip is too old");
  wrapper.unmount();
});

test("a start that takes too long is not called normal", async () => {
  const wrapper = mount(ScreenState, { props: { ...props, status: "starting" } });
  await vi.advanceTimersByTimeAsync(13_000);
  expect(wrapper.text()).toContain("This can take a minute");

  await vi.advanceTimersByTimeAsync(140_000);
  expect(wrapper.text()).toContain("longer than usual");

  await wrapper.setProps({ status: "running" });
  expect(wrapper.text()).toContain("its picture has not come");
  wrapper.unmount();
});
