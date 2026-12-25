import { clearMocks, mockIPC, mockWindows } from "@tauri-apps/api/mocks";
import { emit } from "@tauri-apps/api/event";
import { flushPromises, mount } from "@vue/test-utils";
import { createPinia } from "pinia";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { createMemoryHistory, createRouter } from "vue-router";

import App from "../src/App.vue";
import { routes } from "../src/router.js";

const device = {
  id: "one",
  name: "My phone",
  resolution: "720p", size: [720, 1280],
  status: "running",
  android: "Android 14",
  problem: null,
};

// What jsdom lacks: sizes, drawing and pointer capture.
globalThis.ResizeObserver = class {
  observe() {}
  disconnect() {}
};
globalThis.ImageData = class {
  constructor(data, width, height) {
    Object.assign(this, { data, width, height });
  }
};
const drawn = [];
HTMLCanvasElement.prototype.getContext = () => ({ putImageData: (image) => drawn.push(image) });
HTMLCanvasElement.prototype.setPointerCapture = () => {};
HTMLCanvasElement.prototype.getBoundingClientRect = () => ({ left: 100, top: 0, width: 360, height: 640 });
vi.spyOn(HTMLElement.prototype, "clientWidth", "get").mockReturnValue(900);
vi.spyOn(HTMLElement.prototype, "clientHeight", "get").mockReturnValue(640);

let answers;
let calls;
let frames;
let devices;
let overview;
let router;
let wrapper;

function frame(width, height, rotation = 0) {
  const bytes = new ArrayBuffer(width * height * 4 + 12);
  if (width > 0) new Uint8Array(bytes)[0] = 255;
  const numbers = new DataView(bytes, width * height * 4);
  [width, height, rotation].forEach((number, index) => numbers.setUint32(index * 4, number, true));
  return bytes;
}

function blackFrame(width, height) {
  const bytes = frame(width, height);
  new Uint32Array(bytes, 0, width * height).fill(0xff000000);
  return bytes;
}

beforeEach(() => {
  document.head.innerHTML = '<meta name="color-scheme" content="light dark">';
  calls = [];
  frames = [];
  drawn.length = 0;
  devices = [{ ...device }];
  overview = { choices: {}, last: null };
  let stream = 0;
  answers = {
    get_settings: () => ({ theme: "system", startLastDevice: true }),
    get_platform_info: () => null,
    get_engine_status: () => ({ state: "ready", name: "Android Emulator" }),
    get_images: () => ({ installed: [], available: [], selected: null }),
    get_devices: () => structuredClone({ ...overview, devices }),
    start_device: () => {
      devices[0].status = "starting";
      return structuredClone({ ...overview, devices });
    },
    is_fullscreen: () => false,
    show_manager: () => null,
    shape_phone: () => null,
    set_mini: () => null,
    take_app: () => null,
    get_lock: () => null,
    open_application: () => null,
    prepare_desktop: () => null,
    is_keyboard_shown: () => false,
    show_keyboard: () => null,
    set_fullscreen: () => null,
    open_screen: () => (stream += 1),
    close_screen: () => null,
    // Without another frame, the picture stands still.
    next_frame: () => frames.shift() ?? new Promise(() => {}),
    send_input: () => null,
    toggle_sound: () => null,
    rotate_device: () => true,
    paste: () => null,
    take_screenshot: () => "/Pictures/ThabiPhone/My phone 1.png",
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

async function open(path) {
  router = createRouter({ history: createMemoryHistory(), routes });
  await router.push(path);
  wrapper = mount(App, { attachTo: document.body, global: { plugins: [createPinia(), router] } });
  await flushPromises();
}

const called = (command) => calls.filter(([name]) => name === command).map(([, args]) => args);
const inputs = () => called("send_input").flatMap((args) => args.inputs);
const tool = (label) => wrapper.get(`[role="toolbar"] [aria-label="${label}"]`);
const canvas = () => wrapper.get("canvas");

async function press(label) {
  await tool(label).trigger("click");
  await flushPromises();
}

async function pointer(type, clientX, clientY) {
  canvas().element.dispatchEvent(
    new MouseEvent(type, { clientX, clientY, button: 0, bubbles: true }),
  );
}

test("draws the frames of the device in the size of the window", async () => {
  frames = [frame(360, 640), frame(360, 640)];
  await open("/devices/one");

  expect(called("open_screen")).toEqual([{ id: "one", width: 360, height: 640 }]);
  expect(drawn).toHaveLength(2);
  expect(drawn[0]).toMatchObject({ width: 360, height: 640 });
  expect(canvas().element.width).toBe(360);
});

test("after a start, the splash stays until Android shows more than one colour", async () => {
  let next;
  answers.place_screen = () => null;
  answers.draw_screen = () => new Promise((resolve) => (next = resolve));
  const draw = async (plain) => {
    next({ rotation: "portrait", plain, black: plain });
    await flushPromises();
  };
  devices[0].status = "starting";
  await open("/devices/one");
  vi.useFakeTimers();
  try {
    devices[0].status = "running";
    await emit("devices-changed");
    await flushPromises();
    await draw(true);
    await vi.advanceTimersByTimeAsync(3000);
    expect(wrapper.find(".splash").exists()).toBe(true);
    await draw(false);
    await vi.advanceTimersByTimeAsync(0);
    expect(wrapper.find(".splash").exists()).toBe(false);
  } finally {
    vi.useRealTimers();
  }
});

test("the picture lies behind the page where the system allows it", async () => {
  const look = { rotation: "portrait", plain: false, black: false };
  const looks = [look];
  answers.place_screen = () => null;
  answers.draw_screen = () => looks.shift() ?? new Promise(() => {});
  await open("/devices/one");

  expect(called("place_screen")).toEqual([{ place: { x: 270, y: 0, width: 360, height: 640 } }]);
  expect(called("draw_screen")).toEqual([
    { stream: 1, known: null },
    { stream: 1, known: look },
  ]);
  expect(called("next_frame")).toEqual([]);
  expect(document.documentElement.classList.contains("see-through")).toBe(true);

  await router.push("/devices");
  await flushPromises();
  expect(called("place_screen").at(-1)).toEqual({ place: null });
  expect(document.documentElement.classList.contains("see-through")).toBe(false);
});

test("the page draws by itself when the picture behind it fails", async () => {
  frames = [frame(360, 640)];
  answers.place_screen = () => null;
  answers.draw_screen = () => {
    throw { code: "window", message: "no memory for the picture" };
  };
  await open("/devices/one");

  expect(drawn).toHaveLength(1);
  expect(called("place_screen").at(-1)).toEqual({ place: null });
  expect(document.documentElement.classList.contains("see-through")).toBe(false);
  expect(wrapper.findAll('[role="alert"]').every((alert) => alert.text() === "")).toBe(true);
});

test("a turned device gets a stream that fits the new shape", async () => {
  frames = [frame(360, 640, 1)];
  await open("/devices/one");

  const [, second] = called("open_screen");
  expect(second).toEqual({ id: "one", width: 900, height: 506 });
  expect(called("close_screen")).toEqual([{ stream: 1 }]);

  frames = [];
  await press("Rotate");
  expect(called("rotate_device")).toEqual([{ id: "one", rotation: "portrait" }]);
});

test("devices and settings open in a window of their own", async () => {
  await open("/devices/one");
  await press("Devices and settings");

  expect(called("show_manager")).toHaveLength(1);
  expect(router.currentRoute.value.path).toBe("/devices/one");
  expect(called("close_screen")).toEqual([]);
});

test("the window turns with Android and gets its shape back after a resize", async () => {
  vi.useFakeTimers();
  try {
    frames = [frame(360, 640), frame(360, 640, 1)];
    await open("/devices/one");
    expect(called("shape_phone")).toEqual([
    { turned: false, desktop: false, height: 768 },
    { turned: true, desktop: false, height: 768 },
  ]);

    window.dispatchEvent(new Event("resize"));
    window.dispatchEvent(new Event("resize"));
    await vi.advanceTimersByTimeAsync(300);
    expect(called("shape_phone")).toHaveLength(3);
  } finally {
    vi.useRealTimers();
  }
});

test("the window shows another device when Rust asks for it", async () => {
  devices.push({ ...device, id: "two", name: "Second" });
  await open("/devices/one");
  await emit("show-device", "two");
  await flushPromises();
  expect(called("close_screen")).toEqual([{ stream: 1 }]);
  expect(wrapper.find('section[aria-label="Second"]').exists()).toBe(true);
  await press("Home");
  expect(called("send_input").at(-1).id).toBe("two");
});

test("the mouse becomes a finger, and only while it is pressed", async () => {
  await open("/devices/one");
  await pointer("pointermove", 200, 100);
  await pointer("pointerdown", 280, 320);
  await flushPromises();
  await pointer("pointermove", 370, 320);
  await pointer("pointerup", 460, 640);
  await flushPromises();

  const touch = { type: "touch", finger: 0, rotation: "portrait" };
  expect(inputs()).toEqual([
    { ...touch, x: 0.5, y: 0.5, down: true },
    { ...touch, x: 0.75, y: 0.5, down: true },
    { ...touch, x: 1, y: 1, down: false },
  ]);
});

test("input during a request waits, and only the last movement counts", async () => {
  let answer;
  answers.send_input = () => new Promise((resolve) => (answer = resolve));
  await open("/devices/one");
  await pointer("pointerdown", 100, 0);
  for (const x of [190, 280, 370]) await pointer("pointermove", x, 0);
  await pointer("pointerup", 370, 0);
  expect(called("send_input")).toHaveLength(1);

  answer();
  await flushPromises();
  expect(called("send_input")[1].inputs.map(({ x, down }) => [x, down])).toEqual([
    [0.75, true],
    [0.75, false],
  ]);
});

test("the wheel scrolls with a finger that is lifted again", async () => {
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
  try {
    await open("/devices/one");
    const wheel = { deltaY: 64, clientX: 280, clientY: 320, bubbles: true };
    canvas().element.dispatchEvent(new WheelEvent("wheel", wheel));
    vi.advanceTimersByTime(200);
    vi.useRealTimers();
    await flushPromises();

    expect(inputs().map(({ y, down }) => [y, down])).toEqual([
      [0.5, true],
      [0.4, true],
      [0.4, false],
    ]);
  } finally {
    vi.useRealTimers();
  }
});

test("keys, text, Back and pasting reach Android", async () => {
  await open("/devices/one");
  for (const key of ["M", "Enter", "Escape"]) {
    await canvas().trigger("keydown", { key });
    await canvas().trigger("keyup", { key });
  }
  await canvas().trigger("keydown", { key: "v", metaKey: true });
  await canvas().trigger("keydown", { key: "q", metaKey: true });
  await flushPromises();

  expect(inputs()).toEqual([
    { type: "text", text: "M" },
    { type: "key", key: "Enter", down: true },
    { type: "key", key: "Enter", down: false },
    { type: "key", key: "GoBack", down: true },
    { type: "key", key: "GoBack", down: false },
  ]);
  expect(called("paste")).toEqual([{ id: "one" }]);
});

test("a black screen offers the Power key, and an app in black still gets touches", async () => {
  vi.useFakeTimers();
  try {
    frames = [frame(360, 640), blackFrame(360, 640)];
    await open("/devices/one");
    expect(wrapper.text()).not.toContain("The screen is dark");
    await vi.advanceTimersByTimeAsync(1000);
    expect(wrapper.text()).toContain("The screen is dark");
    await pointer("pointerdown", 280, 320);
    await wrapper.get(".dark button").trigger("click");
    await flushPromises();
    expect(inputs().map((input) => input.key ?? input.type)).toEqual(["touch", "Power", "Power"]);
  } finally {
    vi.useRealTimers();
  }
});

test("the toolbar works, and is one stop for the Tab key", async () => {
  await open("/devices/one");
  await press("Home");
  await press("Recent apps");
  expect(inputs().map((input) => input.key)).toEqual(["GoHome", "GoHome", "AppSwitch", "AppSwitch"]);

  await press("Volume up");
  await press("Mute or unmute");
  expect(inputs().slice(4).map((input) => input.key)).toEqual([
    "AudioVolumeUp",
    "AudioVolumeUp",
  ]);
  expect(called("toggle_sound")).toEqual([{ id: "one" }]);

  await press("Screenshot");
  expect(wrapper.text()).toContain("Saved as /Pictures/ThabiPhone/My phone 1.png");
  await press("Full screen");
  expect(called("set_fullscreen")).toEqual([{ fullscreen: true }]);

  expect(wrapper.findAll('[role="toolbar"] [tabindex="0"]')).toHaveLength(1);
  await tool("Full screen").trigger("keydown", { key: "ArrowUp" });
  expect(document.activeElement).toBe(tool("Mini window").element);
});

test("a launcher starts the phone, and waits for Android's own lock", async () => {
  devices[0].status = "stopped";
  let asked = "org.app";
  let lock = "pin";
  answers.take_app = () => {
    const app = asked;
    asked = null;
    return app;
  };
  answers.get_lock = () => lock;
  await open("/devices/one");
  await emit("open-app");
  await flushPromises();
  expect(called("start_device")).toEqual([{ id: "one" }]);
  expect(called("take_app")).toEqual([]);

  vi.useFakeTimers();
  devices[0].status = "running";
  await emit("devices-changed");
  await vi.advanceTimersByTimeAsync(5000);
  expect(wrapper.text()).toContain("Unlock the phone to open the app.");
  const asks = called("get_lock").length;
  await vi.advanceTimersByTimeAsync(60_000);
  expect(called("get_lock")).toHaveLength(asks);

  lock = null;
  window.dispatchEvent(new Event("keyup"));
  await vi.advanceTimersByTimeAsync(1500);
  expect(called("open_application")).toEqual([{ id: "one", package: "org.app" }]);
  vi.useRealTimers();
});

test("the mini window of an upright phone goes back with its button", async () => {
  await open("/devices/one");
  await press("Mini window");
  expect(called("set_mini")).toEqual([{ mini: true, turned: false, desktop: false, shape: 0.5625, height: innerHeight }]);
  expect(wrapper.find('[role="toolbar"]').exists()).toBe(false);
  await wrapper.get('[aria-label="Back to the full window"]').trigger("click");
  await flushPromises();
  expect(called("set_mini").at(-1).mini).toBe(false);
  expect(wrapper.find('[role="toolbar"]').exists()).toBe(true);
  expect(wrapper.find('[aria-label="Back to the full window"]').exists()).toBe(false);
});

test("full screen turns Android, hides everything else and puts it back", async () => {
  let turn;
  const upright = [frame(360, 640), new Promise((resolve) => (turn = resolve))];
  answers.next_frame = () => upright.shift() ?? new Promise(() => {});
  answers.rotate_device = ({ rotation }) => {
    if (rotation === "landscape") turn(frame(640, 360, 1));
    return true;
  };
  await open("/devices/one");
  const resize = async (fullscreen) => {
    answers.is_fullscreen = () => fullscreen;
    window.dispatchEvent(new Event("resize"));
    await flushPromises();
  };
  vi.useFakeTimers();
  try {
    await resize(true);
    expect(called("rotate_device")).toEqual([{ id: "one", rotation: "landscape" }]);
    const bar = wrapper.get('[role="toolbar"]');
    expect(bar.classes()).toContain("shown");
    await vi.advanceTimersByTimeAsync(3000);
    expect(bar.classes()).not.toContain("shown");
    expect(wrapper.get(".page").classes()).toContain("resting");

    const move = (clientX) =>
      wrapper.get(".page").element.dispatchEvent(new MouseEvent("pointermove", { clientX, bubbles: true }));
    move(200);
    await flushPromises();
    expect(wrapper.get(".page").classes()).not.toContain("resting");
    expect(bar.classes()).toContain("shown");

    // Android gets Escape, and F10 leads to the toolbar and Escape back.
    await canvas().trigger("keydown", { key: "Escape" });
    expect(inputs().at(-1).key).toBe("GoBack");
    await canvas().trigger("keydown", { key: "F10" });
    expect(bar.element.contains(document.activeElement)).toBe(true);
    await wrapper.get("[data-name=back]").trigger("keydown", { key: "Escape" });
    expect(document.activeElement).toBe(canvas().element);

    await resize(false);
    expect(called("rotate_device").at(-1)).toEqual({ id: "one", rotation: "portrait" });
  } finally {
    vi.useRealTimers();
  }
});

test("full screen leaves an app alone that stays upright", async () => {
  answers.rotate_device = () => false;
  answers.is_fullscreen = () => true;
  frames = [frame(360, 640)];
  await open("/devices/one");
  answers.is_fullscreen = () => false;
  window.dispatchEvent(new Event("resize"));
  await flushPromises();
  expect(called("rotate_device")).toHaveLength(1);

  await press("Rotate");
  expect(wrapper.text()).toContain("This app stays upright.");
});

test("a stopped device can be started here, and takes no commands before", async () => {
  devices[0].status = "stopped";
  await open("/devices/one");
  await press("Home");
  expect(called("send_input")).toEqual([]);
  expect(called("open_screen")).toEqual([]);

  await wrapper.get(".splash button").trigger("click");
  await flushPromises();
  expect(called("start_device")).toEqual([{ id: "one" }]);
  expect(wrapper.get(".splash h1").text()).toBe("ThabiPhone");
  expect(wrapper.find(".splash .busy").exists()).toBe(true);
});

test("the phone that opens with ThabiPhone starts its device once", async () => {
  devices[0].status = "stopped";
  await open("/devices/one?start");
  expect(called("start_device")).toEqual([{ id: "one" }]);
  expect(router.currentRoute.value.fullPath).toBe("/devices/one");
  wrapper.unmount();

  calls = [];
  devices[0].status = "stopped";
  await open("/devices/one");
  expect(called("start_device")).toEqual([]);
});

test("a hidden window lets Android rest, and coming back wakes it", async () => {
  frames = [frame(360, 640)];
  answers.phone_seen = () => null;
  await open("/devices/one");
  const hidden = vi.spyOn(document, "hidden", "get").mockReturnValue(true);
  document.dispatchEvent(new Event("visibilitychange"));
  hidden.mockReturnValue(false);
  document.dispatchEvent(new Event("visibilitychange"));
  await flushPromises();
  hidden.mockRestore();
  expect(called("phone_seen")).toEqual([{ id: "one", seen: false }, { id: "one", seen: true }]);

  devices[0].status = "paused";
  await emit("devices-changed");
  await flushPromises();
  // The last picture stays, and the first sign of the person is enough.
  expect(wrapper.find(".splash").exists()).toBe(false);
  window.dispatchEvent(new Event("pointermove"));
  window.dispatchEvent(new Event("pointermove"));
  expect(called("phone_seen")).toHaveLength(3);

  devices[0].status = "running";
  await emit("devices-changed");
  await flushPromises();
  window.dispatchEvent(new Event("pointermove"));
  expect(called("phone_seen")).toHaveLength(3);
});

test("the display of an installation lies on the picture and takes no room from it", async () => {
  await open("/devices/one");

  // These three lie on the canvas, which has the box to itself.
  const [canvas, ...others] = [...wrapper.get(".box").element.children].flatMap((element) =>
    element.localName === "transition-stub" ? [...element.children] : element,
  );
  expect(canvas.tagName).toBe("CANVAS");
  expect(others.map((element) => element.className || element.localName)).toEqual([
    "splash",
    "dark",
    "installation",
  ]);
});

test("the toolbar tells what of the computer Android can use while it runs", async () => {
  Object.assign(devices[0], { camera: false, microphone: true });
  await open("/devices/one");
  expect(tool("Android can use the microphone").findAll("svg")).toHaveLength(1);

  devices[0].status = "stopped";
  await emit("devices-changed");
  await flushPromises();
  expect(wrapper.find(".capture").exists()).toBe(false);
});
