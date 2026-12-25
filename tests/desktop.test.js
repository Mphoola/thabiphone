import { emit } from "@tauri-apps/api/event";
import { clearMocks, mockIPC, mockWindows } from "@tauri-apps/api/mocks";
import { flushPromises, mount } from "@vue/test-utils";
import { createPinia } from "pinia";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { createMemoryHistory, createRouter } from "vue-router";

import App from "../src/App.vue";
import { isEmptyBelow, isPartlyEmpty } from "../src/composables/useFitting.js";
import { routes } from "../src/router.js";

const icon = "data:image/png;base64,AAAA";
const youtube = { package: "com.google.android.youtube", activity: "yt.Home", name: "YouTube", icon, desktop: true, dock: 0 };
const clock = { package: "com.android.deskclock", activity: "clock.Main", name: "Clock", icon, desktop: false, dock: null };
const windowOf = (app, task, more) => ({
  task, package: app.package, visible: true, bounds: [200, 100, 800, 700], framed: true, maximized: false, ...more,
});
const WHOLE = { bounds: [0, 0, 1600, 960], framed: false, maximized: true };

// What jsdom lacks.
const observers = new Set();
const resized = () => observers.forEach((tell) => tell());
globalThis.ResizeObserver = class {
  constructor(tell) {
    this.tell = tell;
  }
  observe() {
    observers.add(this.tell);
  }
  disconnect() {
    observers.delete(this.tell);
  }
};
HTMLElement.prototype.showPopover = function () {
  this.dataset.open = "yes";
};
HTMLElement.prototype.hidePopover = function () {
  delete this.dataset.open;
};
HTMLElement.prototype.scrollTo = () => {};
HTMLDialogElement.prototype.showModal = function () {
  this.open = true;
};
HTMLDialogElement.prototype.close = function (value) {
  this.open = false;
  this.returnValue = value;
  this.dispatchEvent(new Event("close"));
};
vi.spyOn(HTMLElement.prototype, "clientWidth", "get").mockReturnValue(1600);
vi.spyOn(HTMLElement.prototype, "clientHeight", "get").mockReturnValue(960);

vi.spyOn(HTMLCanvasElement.prototype, "getBoundingClientRect").mockReturnValue({ left: 0, top: 44, width: 800, height: 480 });
HTMLElement.prototype.setPointerCapture = () => {};

let answers;
let calls;
let apps;
let windows;
let fullscreen;
let onMac;
let load;
let tellHappened;
let wrapper;
let device;

beforeEach(() => {
  localStorage.clear();
  document.head.innerHTML = '<meta name="color-scheme" content="light dark">';
  calls = [];
  apps = [youtube, clock];
  windows = [];
  fullscreen = false;
  onMac = null;
  load = {
    phone: { cpuPercent: 12.4, memoryUsedBytes: 1.2e9, memoryTotalBytes: 2e9 },
    computer: { cpuPercent: 30, cores: 8, memoryBytes: 3e9 },
  };
  device = { id: "one", name: "My desktop", resolution: "desktop", size: [1600, 960], status: "running", problem: null };
  answers = {
    get_settings: () => ({ theme: "system", startLastDevice: true }),
    get_platform_info: () => null,
    get_engine_status: () => ({ state: "ready", name: "Android Emulator" }),
    get_images: () => ({ installed: [], available: [], selected: null }),
    get_devices: () => ({ choices: {}, last: null, devices: [{ ...device }] }),
    is_fullscreen: () => fullscreen,
    set_fullscreen: (args) => {
      fullscreen = args.fullscreen;
      window.dispatchEvent(new Event("resize"));
    },
    shape_phone: () => null,
    set_mini: () => null,
    take_app: () => null,
    open_application: () => null,
    get_mac_apps: () => onMac,
    add_to_mac: ({ package: name }) => (onMac = [...onMac, name]),
    remove_from_mac: ({ package: name }) => (onMac = onMac.filter((one) => one !== name)),
    prepare_desktop: () => null,
    is_keyboard_shown: () => false,
    show_keyboard: () => null,
    place_screen: () => null,
    cover_arrows: () => null,
    open_screen: () => 1,
    close_screen: () => null,
    draw_screen: () => new Promise(() => {}),
    get_launchables: () => apps,
    keep_app: ({ package: name, place, kept }) => {
      const value = place === "dock" ? (kept ? 9 : null) : kept;
      apps = apps.map((app) => (app.package === name ? { ...app, [place]: value } : app));
    },
    shape_desktop: ({ width, height }) => [1600, Math.min(960, Math.round((1600 * height) / width))],
    close_all_apps: () => {
      windows = [];
    },
    close_app: ({ package: name }) => {
      windows = windows.filter((window) => window.package !== name);
    },
    get_windows: () => [...windows],
    open_window: () => null,
    resize_window: () => null,
    maximize_window: () => null,
    restore_window: () => null,
    minimize_window: () => null,
    arrange_dock: ({ packages }) => {
      apps = apps.map((app) => (packages.includes(app.package) ? { ...app, dock: packages.indexOf(app.package) } : app));
    },
    get_wallpaper: () => ({ lake: "night" }),
    expects_lock: () => false,
    get_lock: () => null,
    open_lock: () => ({ kind: "any", wait: null }),
    unlock: () => null,
    // A picture is only an extra.
    next_frame: () => new ArrayBuffer(0),
    show_notifications: () => null,
    show_network: () => null,
    is_online: () => true,
    stays_upright: () => true,
    fit_window: () => null,
    is_busy: () => false,
    refresh_window: () => true,
    bring_back: () => null,
    place_glass: () => Promise.reject({ kind: "window", message: "the page has its own glass" }),
    set_wallpaper: () => null,
    set_photo: () => null,
    choose_wallpaper: () => null,
    more_wallpapers: () => null,
    get_load: () => load,
    follow_desktop: ({ happened }) => {
      tellHappened = (what) => happened.onmessage(what);
      return new Promise(() => {});
    },
  };
  mockWindows("phone");
  mockIPC(
    (command, args) => {
      calls.push([command, args]);
      return answers[command](args);
    },
    { shouldMockEvents: true },
  );
  vi.useFakeTimers();
});

afterEach(async () => {
  wrapper.unmount();
  // The page lets go of its listeners.
  await flushPromises();
  vi.useRealTimers();
  clearMocks();
});

async function open(id = "one") {
  const router = createRouter({ history: createMemoryHistory(), routes });
  await router.push(`/devices/${id}`);
  wrapper = mount(App, { attachTo: document.body, global: { plugins: [createPinia(), router] } });
  await settle();
}

async function settle(time = 0) {
  await flushPromises();
  await vi.advanceTimersByTimeAsync(time);
  await flushPromises();
}

const called = (command) => calls.filter(([name]) => name === command).map(([, args]) => args);
const drawer = () => wrapper.get('[role="dialog"].drawer');
const inDock = (label) => wrapper.get(`.dock [aria-label="${label}"]`);

async function press(element) {
  await element.trigger("click");
  await settle();
}

test("a desktop has a bar and a dock, and Android's picture is wide", async () => {
  await open();
  expect(called("open_screen")).toEqual([{ id: "one", width: 1600, height: 960 }]);
  expect(wrapper.get("header").text()).toContain("My desktop");
  expect(inDock("YouTube").classes()).not.toContain("open");
  // Not a favourite, and not open.
  expect(wrapper.find('.dock button[aria-label="Clock"]').exists()).toBe(false);
});

test("the drawer finds an app and opens it, and the dock marks it", async () => {
  await open();
  await press(inDock("All apps"));
  expect(drawer().element.dataset.open).toBe("yes");
  await drawer().get("input").setValue("clo");
  expect(drawer().findAll("li")).toHaveLength(1);

  windows = [windowOf(clock, 7)];
  await drawer().get("input").trigger("keydown", { key: "Enter" });
  await settle(700);
  expect(called("open_window")).toEqual([
    { id: "one", package: clock.package, activity: clock.activity },
  ]);
  expect(inDock("Clock, open").classes()).toContain("open");
});

const choices = (menu) => menu.findAll("button").map((item) => item.text());
const choose = (menu, label) => press(menu.findAll("button").find((item) => item.text() === label));

test("a right click keeps an app in the dock, closes it and takes it away", async () => {
  windows = [windowOf(clock, 7)];
  await open();
  await settle(700);
  const menu = wrapper.get(".dock .menu");
  await inDock("Clock, open").trigger("pointerup", { button: 2 });
  await settle();
  expect(choices(menu)).toEqual(["Open", "Keep in dock", "Add to desktop", "Close"]);
  await choose(menu, "Keep in dock");
  await inDock("Clock, open").trigger("pointerup", { button: 2 });
  await settle();
  await choose(menu, "Close");
  await settle(700);
  expect(called("close_app")).toEqual([{ id: "one", package: clock.package }]);
  expect(inDock("Clock").classes()).not.toContain("open");

  // jsdom focuses nothing in a popover.
  const focus = vi.spyOn(HTMLElement.prototype, "focus");
  await inDock("Clock").trigger("keydown", { key: "F10", shiftKey: true });
  await settle();
  expect(focus.mock.contexts.at(-1).textContent.trim()).toBe("Open");
  focus.mockRestore();
  await choose(menu, "Remove from dock");
  expect(wrapper.find('.dock button[aria-label="Clock"]').exists()).toBe(false);
});

test("the drawer puts an app on the desktop and takes it away", async () => {
  await open();
  await press(inDock("All apps"));
  const app = () => drawer().findAll("li button").find((item) => item.text() === "Clock");
  await app().trigger("pointerup", { button: 2 });
  await settle();
  await choose(drawer().get(".menu"), "Add to desktop");
  await app().trigger("pointerup", { button: 2 });
  await settle();
  expect(choices(drawer().get(".menu"))).toEqual(["Open", "Keep in dock", "Remove from desktop"]);
  expect(called("keep_app")).toEqual([
    { id: "one", package: clock.package, place: "desktop", kept: true },
  ]);
});

test("an app that is closed with its X loses its mark in the dock", async () => {
  windows = [windowOf(youtube, 5), windowOf(clock, 7)];
  await open();
  await settle(700);
  expect(inDock("Clock, open").exists()).toBe(true);

  windows = [windowOf(youtube, 5)];
  tellHappened("closed");
  await settle();
  expect(wrapper.find('.dock [aria-label^="Clock"]').exists()).toBe(false);
  expect(called("follow_desktop")).toHaveLength(1);
});

const wallpapers = () => wrapper.get(".wallpapers");
const button = (label) => wallpapers().findAll("button").find((one) => one.text() === label);

test("the drawer opens the wallpapers, which stay open to compare the lakes", async () => {
  await open();
  await press(inDock("All apps"));
  expect(wallpapers().findAll("img")).toHaveLength(0);
  await press(drawer().get("button.wallpaper"));
  expect(wallpapers().element.dataset.open).toBe("yes");
  expect(wallpapers().findAll("img")).toHaveLength(8);

  // A lake shows at once, and the choice stays open to compare.
  await press(button("Lake at dusk"));
  expect(called("set_wallpaper")).toEqual([{ id: "one", light: "dusk" }]);
  expect(wallpapers().element.dataset.open).toBe("yes");

  await press(button("Golden lake"));
  expect(called("set_photo")).toEqual([{ id: "one", photo: "golden-lake" }]);

  await press(button("Choose a picture…"));
  expect(called("choose_wallpaper")).toEqual([{ id: "one" }]);
  expect(wallpapers().element.dataset.open).not.toBe("yes");
});

test("the drawer also leads to the wallpapers, and to those of Android", async () => {
  await open();
  await press(inDock("All apps"));
  await press(drawer().get("button.wallpaper"));
  expect(wallpapers().element.dataset.open).toBe("yes");
  await press(button("More in Android…"));
  expect(called("more_wallpapers")).toEqual([{ id: "one" }]);
});

test("the dock asks for the windows after a tap, and never by itself", async () => {
  await open();
  await settle(60_000);
  const before = called("get_windows").length;
  await settle(60_000);
  expect(called("get_windows")).toHaveLength(before);
  await wrapper.get("canvas").trigger("pointerup");
  await settle(5000);
  expect(called("get_windows")).toHaveLength(before + 2);
});

test("an opening in full screen has a way out without the bar", async () => {
  fullscreen = true;
  answers.expects_lock = () => true;
  answers.get_lock = () => "pin";
  await open();
  await settle();
  expect(wrapper.get("header").classes("covered")).toBe(true);
  await press(wrapper.get(".edge button"));
  expect(fullscreen).toBe(false);
  expect(wrapper.find(".edge").exists()).toBe(false);
});

test("the bar stays in full screen with the way out in words", async () => {
  await open();
  const bar = () => wrapper.get("header");
  await press(bar().get('[aria-label="Full screen"]'));
  expect(fullscreen).toBe(true);
  await settle(60_000);
  expect(bar().text()).toContain("Exit full screen");

  await press(bar().get(".leave"));
  expect(fullscreen).toBe(false);
  expect(bar().find(".leave").exists()).toBe(false);
});

test("F11 ends full screen wherever the focus is", async () => {
  fullscreen = true;
  await open();
  document.activeElement.blur();
  document.body.dispatchEvent(new KeyboardEvent("keydown", { key: "F11", bubbles: true }));
  await settle();
  expect(fullscreen).toBe(false);
});

test("the bar tells what ThabiPhone uses, only while someone can see it", async () => {
  await open();
  const values = () => wrapper.findAll("header dd").map((value) => value.text());
  expect(values()).toEqual(["12%", "60%"]);

  load = { ...load, phone: null };
  await settle(2000);
  expect(values()).toEqual(["–", "–"]);

  const hidden = vi.spyOn(document, "hidden", "get").mockReturnValue(true);
  document.dispatchEvent(new Event("visibilitychange"));
  const asked = called("get_load").length;
  await settle(20_000);
  expect(called("get_load")).toHaveLength(asked);

  hidden.mockReturnValue(false);
  document.dispatchEvent(new Event("visibilitychange"));
  await settle();
  expect(called("get_load")).toHaveLength(asked + 1);
});

test("the splash stays while Android takes its new shape", async () => {
  let ready;
  answers.prepare_desktop = () => new Promise((resolve) => (ready = resolve));
  await open();
  await settle(100);
  expect(wrapper.get(".splash").text()).toContain("This happens only once");
  expect(wrapper.find(".dock").exists()).toBe(false);
  expect(called("get_load")).toEqual([]);
  ready();
  await settle(4000);
  expect(wrapper.find(".dock").exists()).toBe(true);
});

// The page shows Android at half its size, below the bar.
const at = (x, y) => ({ clientX: x / 2, clientY: 44 + y / 2, button: 0, pointerId: 1 });
const canvas = () => wrapper.get("canvas");

test("a window is resized at every edge and corner, and Android sees nothing of it", async () => {
  windows = [windowOf(clock, 7)];
  await open();
  await settle(1500);
  const shape = async (x, y) => {
    await canvas().trigger("pointermove", { ...at(x, y), buttons: 0 });
    return canvas().element.style.cursor;
  };
  expect(await shape(790, 400)).toBe("ew-resize");
  expect(await shape(500, 712)).toBe("ns-resize");
  expect(await shape(205, 695)).toBe("nesw-resize");
  expect(await shape(806, 706)).toBe("nwse-resize");
  expect(await shape(500, 400)).toBe("");

  await canvas().trigger("pointerdown", at(800, 700));
  await canvas().trigger("pointermove", { ...at(900, 760), buttons: 1 });
  expect(wrapper.get(".outline").element.style.width).toBe("350px");
  await canvas().trigger("pointerup", at(900, 760));
  await settle();
  // Never smaller than useful.
  await canvas().trigger("pointerdown", at(200, 400));
  await canvas().trigger("pointermove", { ...at(1500, 400), buttons: 1 });
  await canvas().trigger("pointerup", at(1500, 400));
  await settle();
  expect(called("resize_window").map(({ bounds }) => bounds)).toEqual([[200, 100, 900, 760], [580, 100, 900, 760]]);
  expect(called("send_input")).toEqual([]);
  expect(wrapper.find(".outline").exists()).toBe(false);
});

test("an app fills the screen, makes the dock leave, and gets its old size back", async () => {
  windows = [windowOf(clock, 7), windowOf(youtube, 5)];
  await open();
  await settle(1500);
  await canvas().trigger("pointerdown", at(720, 126));
  windows = [windowOf(clock, 7, WHOLE), windowOf(youtube, 5, { visible: false })];
  await canvas().trigger("pointerup", at(720, 126));
  await settle(1500);
  expect(called("maximize_window")).toEqual([{ id: "one", task: 7, activity: clock.activity }]);

  const dock = () => wrapper.get(".dock").classes();
  expect(dock()).toContain("away");
  await canvas().trigger("pointermove", { clientX: 9, clientY: innerHeight - 2, buttons: 0 });
  expect(dock()).not.toContain("away");
  await canvas().trigger("pointermove", { clientX: 9, clientY: 200, buttons: 0 });
  expect(dock()).toContain("away");

  windows = [windowOf(clock, 7), windowOf(youtube, 5)];
  await press(wrapper.get('header [aria-label="Restore Clock"]'));
  expect(called("restore_window")).toEqual([
    { id: "one", task: 7, activity: clock.activity, bounds: [200, 100, 800, 700] },
  ]);
  await settle(1500);
  expect(dock()).not.toContain("away");
  expect(wrapper.find('header [aria-label="Restore Clock"]').exists()).toBe(false);

  await canvas().trigger("dblclick", at(500, 126));
  expect(called("maximize_window")).toHaveLength(2);
});

test("the recent apps lie on the wallpaper, open and close", async () => {
  windows = [windowOf(clock, 7), windowOf(youtube, 5, { visible: false })];
  await open();
  await settle(1500);
  const recents = () => wrapper.find(".recents");
  await press(inDock("Recent apps"));
  expect(recents().find(".lake.night").exists()).toBe(true);
  expect(recents().findAll("li .name").map((name) => name.text())).toEqual(["Clock", "YouTube"]);

  windows = [windowOf(youtube, 5)];
  await press(recents().get('[aria-label="Close Clock"]'));
  expect(called("close_app")).toHaveLength(1);
  await settle(1500);
  expect(recents().findAll("li")).toHaveLength(1);
  await press(recents().get("li .open"));
  expect(called("open_window")).toHaveLength(1);
  expect(recents().exists()).toBe(false);

  await press(inDock("Recent apps"));
  document.body.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true }));
  await settle();
  expect(recents().exists()).toBe(false);
  expect(called("send_input")).toEqual([]);
});

test("the start screen has its own photo, whatever wallpaper the phone has", async () => {
  answers.prepare_desktop = () => new Promise(() => {});
  answers.get_wallpaper = () => ({ picture: icon });
  answers.get_devices = () => ({
    choices: {}, last: "two",
    devices: [{ id: "two", name: "Mine", resolution: "desktop", size: [1600, 960], status: "starting", problem: null }],
  });
  await open("two");
  expect(wrapper.get(".splash img").attributes("src")).toContain("sunbeams");
  // The window is never upright in between.
  expect(called("shape_phone").map((shape) => shape.desktop)).toEqual([true]);
  expect(wrapper.get(".splash").text()).not.toContain("a minute");
  await settle(12_000);
  expect(wrapper.get(".splash").text()).toContain("a minute");
});

const lockPage = () => wrapper.find("section.lock");
// One picture of Android, and then it stands still.
function pictureOnce() {
  let look = { rotation: "portrait", plain: false, black: false };
  answers.draw_screen = () => {
    const now = look;
    look = null;
    return now ?? new Promise(() => {});
  };
}
async function enter(code) {
  await lockPage().get("input").setValue(code);
  await lockPage().get("form").trigger("submit");
  await settle();
}

test("a phone with a password shows its sign-in on its own wallpaper, and nothing else", async () => {
  let answer;
  pictureOnce();
  answers.expects_lock = () => true;
  answers.get_lock = () => "password";
  answers.unlock = () => new Promise((resolve) => (answer = resolve));
  await open();
  await settle(4000);
  expect(lockPage().find(".lake").exists()).toBe(true);
  expect(wrapper.find(".dock").exists()).toBe(false);
  expect(called("get_launchables")).toEqual([]);
  expect(document.activeElement).toBe(lockPage().get("input").element);

  await enter("wrong one");
  expect(called("unlock")).toEqual([{ id: "one", code: { text: "wrong one" } }]);
  expect(lockPage().get("input").element.value).toBe("");
  answer({ kind: "password", wait: null });
  await settle();
  expect(lockPage().text()).toContain("That password is not right. Try again.");

  await enter("another");
  answer({ kind: "password", wait: 30 });
  await settle();
  expect(lockPage().text()).toContain("Try again in 30 seconds.");
  await enter("too early");
  expect(called("unlock")).toHaveLength(2);
  await settle(30_000);
  expect(lockPage().get("[role=status]").text()).toBe("");

  await enter("right");
  answer(null);
  await settle(4000);
  expect(lockPage().exists()).toBe(false);
  expect(wrapper.find(".dock").exists()).toBe(true);
});

test("a lock that shuts later covers the desktop, and a PIN has only digits", async () => {
  pictureOnce();
  await open();
  await settle(4000);
  expect(lockPage().exists()).toBe(false);
  const covered = () => wrapper.get("header").classes("covered");
  expect(covered()).toBe(false);
  answers.get_lock = () => "pin";
  tellHappened("locked");
  await settle();
  expect(covered()).toBe(true);
  await enter("12a4");
  await settle(100);
  expect(called("unlock")).toEqual([{ id: "one", code: { text: "124" } }]);
  expect(lockPage().exists()).toBe(false);
  expect(covered()).toBe(false);
});

test("a pattern is drawn, and takes the points that a line passes over", async () => {
  answers.expects_lock = () => true;
  answers.get_lock = () => "pattern";
  await open();
  await settle(4000);
  const pad = lockPage().get(".pad");
  pad.element.getBoundingClientRect = () => ({ left: 0, top: 0, width: 210, height: 210 });
  pad.element.setPointerCapture = () => {};
  const at = (x, y) => ({ button: 0, pointerId: 1, clientX: x, clientY: y });
  await pad.trigger("pointerdown", at(35, 35));
  await pad.trigger("pointermove", at(175, 35));
  await pad.trigger("pointermove", at(175, 105));
  await pad.trigger("pointerup", at(175, 105));
  await settle();
  expect(called("unlock")).toEqual([{ id: "one", code: { pattern: [0, 1, 2, 5] } }]);
});

test("the button for more has the file and the screenshot in a menu", async () => {
  answers.take_screenshot = () => "/a/Picture.png";
  await open();
  expect(wrapper.findAll('header [role="group"] > button').map((one) => one.attributes("aria-label")))
    .toEqual(["More", "Mute or unmute", "Notifications", "Network, connected"]);
  await press(wrapper.get('header [aria-label="More"]'));
  const menu = wrapper.get("header .menu");
  expect(menu.element.dataset.open).toBe("yes");
  expect(choices(menu)).toEqual(["Install an app from a file…", "Shared folder", "Take a screenshot", "Record the screen", "Mini window", "Free memory", "On-screen keyboard"]);
  await choose(menu, "Take a screenshot");
  expect(called("take_screenshot")).toEqual([{ id: "one" }]);
});

test("the mini window has nothing but the picture, and Escape ends it", async () => {
  await open();
  await press(wrapper.get('header [aria-label="More"]'));
  const shapes = called("shape_desktop").length;
  await choose(wrapper.get("header .menu"), "Mini window");
  expect(called("set_mini")).toEqual([{ mini: true, turned: true, desktop: true, shape: 0.6, height: innerHeight }]);
  expect(wrapper.find("header").exists()).toBe(false);
  expect(wrapper.find(".dock").exists()).toBe(false);
  // The same picture goes on, and Android keeps its shape.
  resized();
  await settle(1000);
  expect(wrapper.find("canvas").exists()).toBe(true);
  expect(called("shape_desktop")).toHaveLength(shapes);

  await wrapper.get("canvas").trigger("keydown", { key: "Escape" });
  await settle();
  expect(called("set_mini").at(-1).mini).toBe(false);
  expect(called("send_input")).toEqual([]);
  expect(wrapper.find("header").exists()).toBe(true);
  expect(wrapper.find(".dock").exists()).toBe(true);
});

test("an app gets a launcher on the Mac and loses it again, only when asked", async () => {
  onMac = [];
  await open();
  await press(inDock("All apps"));
  const menu = drawer().get(".menu");
  const show = async () => {
    await drawer().findAll("li button")[0].trigger("pointerup", { button: 2 });
    await settle();
  };
  await show();
  expect(choices(menu)).toEqual(["Open", "Keep in dock", "Add to desktop", "Add to Mac"]);
  expect(called("add_to_mac")).toEqual([]);
  await choose(menu, "Add to Mac");
  expect(called("add_to_mac")).toEqual([{ package: clock.package, name: "Clock", icon }]);
  expect(wrapper.get(".message").text()).toContain("Clock is now in Applications");
  await show();
  await choose(menu, "Remove from Mac");
  expect(called("remove_from_mac")).toEqual([{ package: clock.package }]);
  await show();
  expect(choices(menu)).toContain("Add to Mac");
});

test("a launcher opens its app once the phone is unlocked", async () => {
  let asked = clock.package;
  answers.take_app = () => {
    const app = asked;
    asked = null;
    return app;
  };
  answers.expects_lock = () => true;
  answers.get_lock = () => "pin";
  pictureOnce();
  await open();
  await settle(4000);
  await emit("open-app");
  await settle();
  expect(called("take_app")).toEqual([]);
  await enter("1234");
  await settle(4000);
  expect(called("open_window")).toEqual([{ id: "one", package: clock.package, activity: clock.activity }]);

  // ThabiPhone runs already.
  asked = youtube.package;
  await emit("open-app");
  await settle();
  expect(called("open_window").at(-1).package).toBe(youtube.package);
  asked = "org.gone";
  await emit("open-app");
  await settle();
  expect(called("open_application")).toEqual([{ id: "one", package: "org.gone" }]);
});

test("full screen has to end before the mini window", async () => {
  fullscreen = true;
  await open();
  await press(wrapper.get('header [aria-label="More"]'));
  await choose(wrapper.get("header .menu"), "Mini window");
  expect(called("set_mini")).toEqual([]);
  expect(wrapper.text()).toContain("Leave full screen first.");
});

test("freeing memory tells what it brought inside Android", async () => {
  answers.free_memory = () => 332 * 1024 ** 2;
  await open();
  await wrapper.get('[aria-label="More"]').trigger("click", { detail: 1 });
  await settle();
  await choose(wrapper.get("header .menu"), "Free memory");
  await settle();
  expect(called("free_memory")).toEqual([{ id: "one" }]);
  expect(wrapper.get(".message").text()).toBe("332 MB more for apps inside Android.");
});

test("a recording shows its time in the bar until it is stopped", async () => {
  let finish;
  answers.record_screen = () => new Promise((resolve) => (finish = resolve));
  answers.stop_recording = () => finish("/Movies/ThabiPhone/My desktop 1.mp4");
  await open();
  expect(wrapper.find(".recording").exists()).toBe(false);
  await press(wrapper.get('header [aria-label="More"]'));
  await choose(wrapper.get("header .menu"), "Record the screen");
  await settle();
  await vi.advanceTimersByTimeAsync(65_000);
  expect(wrapper.get(".recording").text()).toBe("1:05");

  await wrapper.get('[aria-label="Stop recording"]').trigger("click");
  await settle();
  expect(called("record_screen")).toEqual([{ id: "one" }]);
  expect(called("stop_recording")).toHaveLength(1);
  expect(wrapper.find(".recording").exists()).toBe(false);
  expect(wrapper.get(".message").text()).toBe("Saved as /Movies/ThabiPhone/My desktop 1.mp4");
});

test("the dock opens an app, brings it to the front, and puts it away", async () => {
  apps = [youtube, { ...clock, dock: 1 }];
  await open();
  await settle(1500);
  await press(inDock("Clock"));
  windows = [windowOf(youtube, 5), windowOf(clock, 7)];
  await settle(1500);
  await press(inDock("Clock, open"));
  expect(called("open_window")).toHaveLength(2);
  expect(called("minimize_window")).toEqual([]);

  windows = [windowOf(clock, 7), windowOf(youtube, 5)];
  await settle(1500);
  await press(inDock("Clock, open"));
  expect(called("minimize_window")).toEqual([{ id: "one", task: 7 }]);
  // After Home, nothing is in front.
  windows = [windowOf(clock, 7, { visible: false })];
  await settle(1500);
  await press(inDock("Clock, open"));
  expect(called("open_window")).toHaveLength(3);
});

const maps = { package: "org.maps", activity: "maps.Main", name: "Maps", icon, desktop: false, dock: 2 };
const order = () => wrapper.findAll(".dock .apps button").map((one) => one.attributes("aria-label"));

test("an app is dragged to another place in the dock, and a click is no drag", async () => {
  apps = [youtube, { ...clock, dock: 1 }, maps];
  // Each button is 40 pixels wide.
  const index = (element) => [...element.parentElement.children].indexOf(element);
  vi.spyOn(HTMLElement.prototype, "offsetLeft", "get").mockImplementation(function () { return index(this) * 40; });
  vi.spyOn(HTMLElement.prototype, "offsetWidth", "get").mockReturnValue(40);
  await open();
  const button = inDock("YouTube");
  const pointer = (x) => ({ clientX: x, clientY: 5, button: 0, pointerId: 1 });

  await button.trigger("pointerdown", pointer(20));
  await button.trigger("pointermove", pointer(23));
  await button.trigger("pointerup", pointer(23));
  expect(wrapper.find(".line").exists()).toBe(false);

  await button.trigger("pointerdown", pointer(20));
  await button.trigger("pointermove", pointer(85));
  expect(wrapper.get(".line").element.style.left).toBe("78px");
  await button.trigger("pointerup", pointer(85));
  await press(button);
  expect(called("arrange_dock")).toEqual([{ id: "one", packages: [clock.package, youtube.package, maps.package] }]);
  expect(order()).toEqual(["Clock", "YouTube", "Maps"]);
  expect(called("open_window")).toEqual([]);
  expect(wrapper.get(".moved").text()).toBe("YouTube, place 2 of 3");

  // Without a pointer.
  await inDock("Maps").trigger("pointerup", { button: 2 });
  await settle();
  await choose(wrapper.get(".dock .menu"), "Move left");
  expect(order()).toEqual(["Clock", "Maps", "YouTube"]);
});

test("the name of a button comes after a rest of the pointer", async () => {
  vi.spyOn(HTMLButtonElement.prototype, "getBoundingClientRect").mockReturnValue({ left: 10, width: 40, top: 800 });
  await open();
  const label = () => document.querySelector("body > .label")?.textContent.trim();
  await inDock("YouTube").trigger("pointerover", { buttons: 0 });
  await settle(400);
  expect(label()).toBeUndefined();
  await settle(200);
  expect(label()).toBe("YouTube");
  await inDock("YouTube").trigger("pointerout");
  await inDock("All apps").trigger("pointerover", { buttons: 0 });
  await settle(10);
  expect(label()).toBe("All apps");
  await inDock("All apps").trigger("pointerout");
  await settle(200);
  expect(label()).toBeUndefined();
  HTMLButtonElement.prototype.getBoundingClientRect.mockRestore();
});

test("an app that was installed inside Android comes into the dock with its window", async () => {
  apps = [youtube];
  await open();
  await settle(1500);
  const before = called("get_launchables").length;
  apps = [youtube, clock];
  windows = [windowOf(clock, 7), windowOf({ package: "org.unknown" }, 8)];
  tellHappened("closed");
  await settle(5000);
  expect(inDock("Clock, open").exists()).toBe(true);
  expect(called("get_launchables")).toHaveLength(before + 1);
});

test("the bar shows whether Android has a connection", async () => {
  await open();
  const network = () => wrapper.get('header [aria-label^="Network"]');
  expect(network().attributes("aria-label")).toBe("Network, connected");
  answers.is_online = () => false;
  tellHappened("network");
  await settle();
  expect(network().attributes("aria-label")).toBe("Network, not connected");
  await press(network());
  expect(called("show_network")).toEqual([{ id: "one" }]);
});

// A picture of the screen, white, with something drawn between two edges.
const drawn = (from, to, [width, height] = [160, 96]) => {
  const data = new Uint8ClampedArray(width * height * 4).fill(255);
  for (let y = 0; y < height; y += 7) for (let x = from; x < to; x += 1) data[(y * width + x) * 4] = 0;
  return { data, width, height };
};

test("an app that fills only the left part of its window is noticed", () => {
  const bounds = [20, 10, 120, 90];
  expect(isPartlyEmpty(drawn(22, 80), bounds)).toBe(true);
  expect(isPartlyEmpty(drawn(22, 118), bounds)).toBe(false);
  // Something in the middle, and nothing at all.
  expect(isPartlyEmpty(drawn(50, 90), bounds)).toBe(false);
  expect(isPartlyEmpty(drawn(0, 0), bounds)).toBe(false);
});

test("only the height that a window has gained counts as empty", () => {
  const picture = drawn(22, 118);
  picture.data.fill(255, 60 * 160 * 4);
  expect(isEmptyBelow(picture, [20, 10, 120, 90], 32)).toBe(true);
  // It ends higher or lower than the window did before, or the window is as high as before.
  expect(isEmptyBelow(picture, [20, 10, 120, 90], 45)).toBe(false);
  expect(isEmptyBelow(picture, [20, 10, 120, 90], 0)).toBe(false);
});

test("an app that keeps its old size is refreshed once, and only when nobody uses it", async () => {
  globalThis.ImageData = class {
    constructor(data, width, height) {
      Object.assign(this, { data, width, height });
    }
  };
  windows = [windowOf(clock, 7)];
  await open();
  await settle(1500);
  const { data, width, height } = drawn(20, 50);
  const bytes = new Uint8Array(data.length + 12);
  bytes.set(data);
  const numbers = new DataView(bytes.buffer, data.length);
  numbers.setUint32(0, width, true);
  numbers.setUint32(4, height, true);
  answers.next_frame = () => bytes.buffer.slice(0);
  const offer = () => wrapper.find(".offer");
  const edge = (x) => ({ clientX: x / 2, clientY: 44 + 200, button: 0, buttons: 1, pointerId: 1 });
  const drag = async (from, to) => {
    await wrapper.get("canvas").trigger("pointerdown", edge(from));
    await wrapper.get("canvas").trigger("pointermove", edge(to));
    await wrapper.get("canvas").trigger("pointerup", edge(to));
    await settle(6000);
  };
  await drag(800, 900);
  expect(called("resize_window")).toHaveLength(1);
  expect(called("refresh_window")).toEqual([{ id: "one", task: 7, activity: "clock.Main" }]);
  expect(offer().exists()).toBe(false);

  answers.is_busy = () => true;
  await drag(800, 900);
  expect(called("refresh_window")).toHaveLength(1);
  expect(offer().text()).toContain("Clock kept its old size");
  // Android could not end it, so it starts from its beginning.
  answers.refresh_window = () => false;
  await press(offer().get(".fit"));
  expect(called("fit_window")).toEqual([{ id: "one", task: 7, activity: "clock.Main" }]);
  expect(offer().exists()).toBe(false);
});

test("all recent apps close at once, and the desktop is left", async () => {
  windows = [windowOf(clock, 7), windowOf(youtube, 8, { visible: false })];
  await open();
  await settle(1500);
  await press(inDock("Recent apps"));
  await press(wrapper.get(".recents .all"));
  await settle(1500);
  expect(called("close_all_apps")).toEqual([{ id: "one" }]);
  expect(wrapper.find(".recents").exists()).toBe(false);

  await press(inDock("Recent apps"));
  expect(wrapper.get(".recents").text()).toBe("No app is open.");
  expect(wrapper.find(".recents .all").exists()).toBe(false);
});

test("the desktop takes the shape of a maximized window", async () => {
  await open();
  await settle(1500);
  expect(called("shape_desktop")).toEqual([{ id: "one", width: 1600, height: 960 }]);

  const high = vi.spyOn(HTMLElement.prototype, "clientHeight", "get").mockReturnValue(872);
  resized();
  await settle(1000);
  high.mockReturnValue(960);
  expect(called("shape_desktop").at(-1)).toEqual({ id: "one", width: 1600, height: 872 });
  // The picture is asked for once more, in the new shape.
  expect(called("open_screen").at(-1)).toMatchObject({ width: 1600, height: 872 });
});

test("Back leaves an app open that has nothing to go back to", async () => {
  windows = [windowOf(clock, 7, { leaves: false })];
  await open();
  await settle(1500);
  const back = { id: "one", package: clock.package, activity: "clock.Main", framed: true };
  tellHappened("left");
  await settle();
  expect(called("bring_back")).toEqual([]);

  await press(inDock("Back"));
  tellHappened("left");
  await settle();
  expect(called("bring_back")).toEqual([back]);

  // The arrow in the title bar, but not the rest of the window.
  const at = (x) => ({ clientX: x / 2, clientY: 44 + 60, button: 0, pointerId: 1 });
  await wrapper.get("canvas").trigger("pointerup", at(500));
  tellHappened("left");
  await wrapper.get("canvas").trigger("pointerup", at(220));
  tellHappened("left");
  await settle();
  expect(called("bring_back")).toEqual([back, back]);
});

test("an app on its first page has no arrow for Back", async () => {
  await open();
  await settle(1500);
  const covered = () => called("cover_arrows").at(-1)?.covers ?? [];
  const at = (x, y) => ({ clientX: x / 2, clientY: 44 + y / 2, button: 0, pointerId: 1 });
  const touches = () => called("send_input").length;
  const click = async (x, y) => {
    await wrapper.get("canvas").trigger("pointerdown", at(x, y));
    await wrapper.get("canvas").trigger("pointerup", at(x, y));
    await settle(1500);
  };

  // Android does not know, but nobody has used the app yet.
  windows = [windowOf(clock, 7)];
  tellHappened("closed");
  await settle();
  expect(covered()).toEqual([{ x: 210 / 1600, y: 108 / 960, width: 34 / 1600, height: 36 / 960 }]);
  await click(225, 125);
  expect(touches()).toBe(0);
  tellHappened("left");
  await settle();
  expect(called("bring_back")).toEqual([]);

  await click(500, 400);
  expect(covered()).toEqual([]);
  expect(touches()).toBeGreaterThan(0);
  // Back has nothing left to go back to.
  await click(225, 125);
  await press(inDock("Back"));
  tellHappened("left");
  await settle();
  expect(covered()).toHaveLength(1);

  // Android knows it for this one, whatever was pressed.
  windows = [windowOf(clock, 7, { leaves: true })];
  await click(500, 400);
  expect(covered()).toHaveLength(1);
  windows = [windowOf(clock, 7, { leaves: false })];
  await click(500, 400);
  expect(covered()).toEqual([]);

  // Another window lies over the arrow, or its own follows the pointer.
  windows = [windowOf(youtube, 8, { bounds: [150, 80, 600, 600] }), windowOf(clock, 7, { leaves: true })];
  tellHappened("closed");
  await settle();
  expect(covered().map(({ x }) => x * 1600)).toEqual([160]);
  await wrapper.get("canvas").trigger("pointerdown", at(300, 100));
  await wrapper.get("canvas").trigger("pointermove", at(340, 130));
  expect(covered()).toEqual([]);
  await wrapper.get("canvas").trigger("pointerup", at(340, 130));
  await settle(1500);
  expect(covered()).toHaveLength(1);
});

test("an app that was open before keeps its arrow", async () => {
  windows = [windowOf(clock, 7)];
  await open();
  await settle(1500);
  expect(called("cover_arrows").flatMap(({ covers }) => covers)).toEqual([]);
});

test("the keyboard on the screen is a switch in the menu", async () => {
  await open();
  await settle(1500);
  const choose = async () => {
    await wrapper.get('[aria-label="More"]').trigger("click", { detail: 1 });
    await settle();
    await press(wrapper.get('.menu[data-open] [role="menuitemcheckbox"]'));
    // Stays for a moment, so that the change can be seen.
    const mark = wrapper.get('.menu[data-open] [role="menuitemcheckbox"]').attributes("aria-checked");
    await settle(400);
    expect(wrapper.find(".menu[data-open]").exists()).toBe(false);
    return mark;
  };
  expect(await choose()).toBe("true");
  expect(await choose()).toBe("false");
  expect(called("show_keyboard")).toEqual([
    { id: "one", shown: true },
    { id: "one", shown: false },
  ]);
});

test("the bar tells what of the computer Android can use", async () => {
  const { devices, ...rest } = answers.get_devices();
  await open();
  expect(wrapper.find(".capture").exists()).toBe(false);

  answers.get_devices = () => ({ ...rest, devices: [{ ...devices[0], camera: true, microphone: true }] });
  await emit("devices-changed");
  await settle();
  expect(wrapper.get("header .capture").attributes("aria-label")).toBe("Android can use the camera and the microphone");
});

const power = async (label) => {
  await press(inDock("All apps"));
  await wrapper.get('.drawer [aria-label="Power"]').trigger("click", { detail: 1 });
  await settle();
  await press(wrapper.findAll('.menu[data-open] [role="menuitem"]').find((item) => item.text() === label));
};
const asked = () => wrapper.find("dialog[open] h1");

test("Escape is left to the browser in a menu, and leads to Android from elsewhere", async () => {
  await open();
  const escape = (element) => {
    const event = new KeyboardEvent("keydown", { key: "Escape", bubbles: true, cancelable: true });
    element.dispatchEvent(event);
    return event.defaultPrevented;
  };
  await press(inDock("All apps"));
  await press(drawer().get(".power"));
  expect(escape(drawer().get('[role="menuitem"]').element)).toBe(false);
  expect(escape(drawer().get("input").element)).toBe(false);

  // The browser does not give the focus back from a menu inside the card.
  const button = wrapper.get('header [aria-label="More"]');
  button.element.focus();
  await press(button);
  document.activeElement.blur();
  const closed = Object.assign(new Event("toggle"), { newState: "closed" });
  wrapper.get("header .menu").element.dispatchEvent(closed);
  expect(document.activeElement).toBe(button.element);

  expect(escape(inDock("All apps").element)).toBe(true);
});

test("the power button locks a phone, and offers a screen lock to one without", async () => {
  answers.lock_device = () => false;
  answers.choose_code = () => null;
  await open();
  await power("Lock");
  expect(drawer().element.dataset.open).not.toBe("yes");
  expect(asked().text()).toContain("no screen lock");
  wrapper.get("dialog[open]").element.close("confirm");
  await settle();
  expect(called("choose_code")).toEqual([{ id: "one" }]);

  answers.lock_device = () => true;
  answers.get_lock = () => "pin";
  document.body.dispatchEvent(new KeyboardEvent("keydown", { key: "l", metaKey: true, ctrlKey: true, bubbles: true }));
  await settle();
  expect(called("lock_device")).toHaveLength(2);
  expect(wrapper.get("header").classes("covered")).toBe(true);
});

test("a phone that was sent to sleep wakes with a click, and not with the mouse", async () => {
  answers.is_working = () => false;
  answers.sleep_device = () => null;
  answers.phone_seen = () => null;
  await open();
  await power("Sleep");
  expect(wrapper.text()).toContain("Sleeping.");
  device.status = "paused";
  await emit("devices-changed");
  await settle();
  document.body.dispatchEvent(new Event("pointermove", { bubbles: true }));
  document.body.dispatchEvent(new KeyboardEvent("keydown", { key: "Shift", bubbles: true }));
  await settle();
  expect(called("phone_seen")).toEqual([]);

  // It asks for the code before anything of the desktop shows.
  let answer;
  answers.get_lock = () => new Promise((resolve) => (answer = resolve));
  document.body.dispatchEvent(new Event("pointerdown", { bubbles: true }));
  await settle();
  expect(called("phone_seen")).toEqual([{ id: "one", seen: true }]);
  device.status = "running";
  await emit("devices-changed");
  await settle();
  expect(wrapper.text()).toContain("Sleeping.");
  answer("pin");
  await settle(1000);
  expect(wrapper.text()).not.toContain("Sleeping.");
  expect(wrapper.get("header").classes("covered")).toBe(true);
});

test("sleep says first that something still runs", async () => {
  answers.is_working = () => true;
  await open();
  await power("Sleep");
  expect(asked().text()).toContain("still running");
  wrapper.get("dialog[open]").element.close("cancel");
  await settle();
  expect(asked().exists()).toBe(false);
  expect(called("sleep_device")).toEqual([]);
});

test("a restart is confirmed, and shutting down closes the window", async () => {
  answers.close_phone = () => null;
  let done;
  answers.restart_device = () => new Promise((resolve) => (done = resolve));
  await open();
  await power("Restart");
  expect(called("restart_device")).toEqual([]);
  wrapper.get("dialog[open]").element.close("confirm");
  await settle();
  expect(called("restart_device")).toEqual([{ id: "one" }]);
  expect(wrapper.get(".splash").text()).toContain("Restarting");
  done(answers.get_devices());
  await settle(1000);

  await power("Shut down");
  expect(called("close_phone")).toHaveLength(1);
});
