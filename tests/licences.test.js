import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { flushPromises, mount } from "@vue/test-utils";
import { afterEach, expect, test, vi } from "vitest";

import AboutLicences from "../src/components/settings/AboutLicences.vue";

afterEach(clearMocks);

async function toggle(details, open) {
  details.element.open = open;
  await details.trigger("toggle");
  await flushPromises();
}

test("names the public source, and reads the licences once when they are wanted", async () => {
  let reads = 0;
  mockIPC((command) => {
    if (command !== "get_licences") return null;
    reads += 1;
    return [{ name: "QEMU", text: "GNU GENERAL PUBLIC LICENSE" }];
  });
  const wrapper = mount(AboutLicences);
  expect(wrapper.text()).toContain("https://github.com/Mphoola/thabiphone-engine");
  expect(reads).toBe(0);

  // A photo needs its photographer, its licence and what was done to it.
  const photos = wrapper.findAll(".photos li").map((one) => one.text());
  expect(photos).toHaveLength(8);
  for (const photo of photos) expect(photo).toMatch(/: .+, CC BY.+, cropped.+commons\.wikimedia\.org.+creativecommons\.org/);

  const list = wrapper.get("details.texts");
  await toggle(list, true);
  // The licence of ThabiPhone is loaded as a file of its own.
  await vi.waitFor(() => expect(wrapper.findAll("pre")).toHaveLength(2));
  const [own, engine] = wrapper.findAll("pre").map((one) => one.text());
  expect(own).toContain("Version 3, 29 June 2007");
  expect(engine).toBe("GNU GENERAL PUBLIC LICENSE");

  await toggle(list, false);
  await toggle(list, true);
  expect(reads).toBe(1);
});

test("loads the notices of the packages only when they are wanted", async () => {
  mockIPC(() => []);
  const wrapper = mount(AboutLicences);
  const list = wrapper.get("details.packages");
  expect(list.find("pre").exists()).toBe(false);
  await toggle(list, true);
  await vi.waitFor(() => expect(list.get("pre").text()).toBe("Only a built ThabiPhone has this list."));
});
