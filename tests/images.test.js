import { clearMocks, mockIPC, mockWindows } from "@tauri-apps/api/mocks";
import { flushPromises, mount } from "@vue/test-utils";
import { createPinia } from "pinia";
import { afterEach, beforeEach, expect, test } from "vitest";

import AndroidImagesPage from "../src/pages/AndroidImagesPage.vue";

const sdkImage = {
  id: "android-34/google_apis/arm64-v8a",
  name: "Android 14",
  abi: "arm64-v8a",
  revision: "14",
  googleServices: true,
  origin: "androidSdk",
  sizeBytes: 4.2e9,
  problem: null,
};
const playImage = { ...sdkImage, id: "play", name: "Android 17", playStore: true, sizeBytes: 8.8e9 };
const ownImage = {
  ...sdkImage,
  id: "own",
  name: "Android 14 lean",
  googleServices: false,
  origin: "thabiPhone",
};
const leanImage = {
  id: "lean",
  name: "Android 14",
  abi: "arm64-v8a",
  revision: "4",
  googleServices: false,
  downloadBytes: 705115396,
  receivedBytes: 0,
  licenseUrl: "https://developer.android.com/studio/terms",
};

// jsdom does not implement modal dialogs. This does what a browser does when
// one opens and when a button of its form is pressed.
HTMLDialogElement.prototype.showModal = function () {
  this.open = true;
};
document.addEventListener("submit", (event) => {
  event.preventDefault();
  const dialog = event.target.closest("dialog");
  dialog.returnValue = event.submitter.value;
  dialog.open = false;
  dialog.dispatchEvent(new Event("close"));
});

let answers;
let calls;
let wrapper;

beforeEach(() => {
  calls = [];
  answers = {
    get_images: () => ({ installed: [sdkImage, playImage], available: [leanImage], selected: null }),
  };
  mockWindows("main");
  mockIPC((command, args) => {
    calls.push([command, args]);
    return answers[command](args);
  });
});

afterEach(() => {
  wrapper.unmount();
  clearMocks();
});

async function openPage() {
  wrapper = mount(AndroidImagesPage, {
    attachTo: document.body,
    global: { plugins: [createPinia()] },
  });
  await flushPromises();
}

const button = (text) => wrapper.findAll("button").find((item) => item.text() === text);
const called = (command) => calls.filter(([name]) => name === command);

async function press(text) {
  await button(text).trigger("click");
  await flushPromises();
}

test("lists installed images and the one that can be downloaded", async () => {
  await openPage();

  const text = wrapper.text();
  for (const part of ["Google services, 4.2 GB", "Play Store, 8.8 GB", "From Android Studio", "705 MB download"]) {
    expect(text).toContain(part);
  }
  expect(button("Remove")).toBeUndefined();
});

test("selecting an image shows Rust's answer", async () => {
  answers.select_image = ({ id }) => ({ installed: [sdkImage], available: [], selected: id });
  await openPage();

  await wrapper.get("input[type=radio]").trigger("click");
  await flushPromises();

  expect(wrapper.get("input[type=radio]").element.checked).toBe(true);
});

test("an image that could not be selected does not look selected", async () => {
  answers.select_image = () => Promise.reject({ code: "storage", message: "Disk is full" });
  await openPage();

  await wrapper.get("input[type=radio]").trigger("click");
  await flushPromises();

  expect(wrapper.get("input[type=radio]").element.checked).toBe(false);
  expect(wrapper.get('[role="alert"]').text()).toContain("Disk is full");
});

test("an unusable image explains why and cannot be selected", async () => {
  const problem = "The file system.img is missing.";
  answers.get_images = () => ({
    installed: [{ ...sdkImage, problem }],
    available: [],
    selected: null,
  });
  await openPage();

  expect(wrapper.text()).toContain(problem);
  expect(wrapper.get("input[type=radio]").element.disabled).toBe(true);
});

test("a download needs the licence, shows progress and ends installed", async () => {
  let finish;
  answers.download_image = () => new Promise((resolve) => (finish = resolve));
  await openPage();

  await press("Download");
  expect(wrapper.get("dialog").text()).toContain(leanImage.licenseUrl);
  expect(called("download_image")).toHaveLength(0);
  await press("Accept and download");

  const [, args] = called("download_image")[0];
  expect(args).toMatchObject({ id: "lean", licenseAccepted: true });

  args.progress.onmessage({ stage: "downloading", receivedBytes: 352e6, totalBytes: 705115396 });
  await flushPromises();
  expect(wrapper.text()).toContain("352 MB of 705 MB");
  expect(wrapper.get("progress").element.value).toBe(352e6);

  args.progress.onmessage({ stage: "verifying" });
  await flushPromises();
  expect(wrapper.text()).toContain("Checking the file");
  expect(button("Cancel download")).toBeUndefined();

  finish({ installed: [sdkImage, ownImage], available: [], selected: null });
  await flushPromises();
  expect(wrapper.find("progress").exists()).toBe(false);
  expect(wrapper.text()).toContain("Android 14 lean");
});

test("closing the question downloads nothing", async () => {
  await openPage();

  await press("Download");
  await wrapper.get("dialog button[value=cancel]").trigger("click");
  await flushPromises();

  expect(called("download_image")).toHaveLength(0);
});

test("a stopped download explains why and can be continued", async () => {
  answers.download_image = () => {
    answers.get_images = () => ({
      installed: [],
      available: [{ ...leanImage, receivedBytes: 100e6 }],
      selected: null,
    });
    return Promise.reject({ code: "download", message: "The connection ended too early" });
  };
  await openPage();

  await press("Download");
  await press("Accept and download");

  expect(wrapper.get('[role="alert"]').text()).toContain("ended too early");
  expect(wrapper.text()).toContain("100 MB already downloaded");
  expect(button("Continue download")).toBeDefined();
});

test("cancelling is not shown as a problem", async () => {
  let stop;
  answers.download_image = () => new Promise((_, reject) => (stop = reject));
  answers.cancel_image_download = () => stop({ code: "download_cancelled", message: "Cancelled" });
  await openPage();
  await press("Download");
  await press("Accept and download");
  called("download_image")[0][1].progress.onmessage({
    stage: "downloading",
    receivedBytes: 1e6,
    totalBytes: 705115396,
  });
  await flushPromises();

  await press("Cancel download");

  expect(wrapper.find("progress").exists()).toBe(false);
  expect(wrapper.find('[role="alert"]').exists()).toBe(false);
});

test("an image is removed only after confirmation", async () => {
  answers.get_images = () => ({ installed: [ownImage], available: [], selected: "own" });
  answers.remove_image = () => ({ installed: [], available: [leanImage], selected: null });
  await openPage();

  await press("Remove");
  expect(called("remove_image")).toHaveLength(0);
  await wrapper.get("dialog button[value=confirm]").trigger("click");
  await flushPromises();

  expect(called("remove_image")[0][1]).toEqual({ id: "own" });
  expect(wrapper.text()).toContain("No Android images");
});

test("a complete file is installed, and an unfinished one can be deleted", async () => {
  const complete = { ...leanImage, receivedBytes: leanImage.downloadBytes };
  answers.get_images = () => ({ installed: [], available: [complete], selected: null });
  answers.discard_image_download = () => ({ installed: [], available: [leanImage], selected: null });
  await openPage();

  expect(button("Install")).toBeDefined();
  await press("Delete file");
  expect(called("discard_image_download")).toHaveLength(0);
  await wrapper.findAll("dialog")[1].get("button[value=confirm]").trigger("click");
  await flushPromises();

  expect(called("discard_image_download")[0][1]).toEqual({ id: "lean" });
  expect(button("Download")).toBeDefined();
  expect(button("Delete file")).toBeUndefined();
});
