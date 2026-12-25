import { computed, onMounted, onUnmounted, ref, watch } from "vue";

import * as backend from "../services/backend.js";
import { readWallpaper } from "./useWallpaper.js";

// Android needs a moment to open or close a window, and longer to start an app.
const LOOKS = [300, 1200];
const RETRY_PAUSE = 2000;
const RETRIES = 5;
// Open apps that nobody keeps in the dock share what is left of this.
const MOST_IN_DOCK = 9;

// The apps and windows of a desktop. Nothing here asks again and again: the
// windows are read after something happened that can change them.
export function useDesktop({ id, ready, attempt, onLeft, onLocked }) {
  const apps = ref([]);
  const windows = ref([]);
  // Whether a window may have moved since they were read.
  const stale = ref(false);
  const online = ref(true);
  // Apps without an entry of their own are asked for only once.
  const asked = new Set();
  let timers = [];
  let retryTimer;
  let followTimer;

  const appOf = (window) => apps.value.find((app) => app.package === window.package);
  const isOpen = (app) => windows.value.some((window) => window.package === app.package);
  // The window that lies on top. After Home, there is none.
  const front = computed(() => windows.value.find((window) => window.visible) ?? null);
  const docked = computed(() => {
    const kept = apps.value
      .filter((app) => app.dock !== null)
      .toSorted((one, other) => one.dock - other.dock);
    const others = windows.value.map(appOf).filter(Boolean);
    return [...new Set([...kept, ...others])].slice(0, Math.max(MOST_IN_DOCK, kept.length));
  });
  async function loadApps(retries = RETRIES) {
    clearTimeout(retryTimer);
    try {
      const list = await backend.getLaunchables(id.value);
      apps.value = list.toSorted((one, other) => one.name.localeCompare(other.name));
    } catch (error) {
      // The home app answers a moment after Android has started.
      if (retries > 0) retryTimer = setTimeout(() => loadApps(retries - 1), RETRY_PAUSE);
      else attempt(() => Promise.reject(error));
    }
  }

  const loadWindows = () =>
    attempt(async () => {
      windows.value = await backend.getWindows(id.value);
      stale.value = false;
      // An app that was installed inside Android, such as from the Play Store.
      const unknown = windows.value.filter((window) => !appOf(window) && !asked.has(window.package));
      unknown.forEach((window) => asked.add(window.package));
      if (unknown.length > 0) loadApps();
    });

  function look() {
    timers.forEach(clearTimeout);
    if (ready.value) timers = LOOKS.map((time) => setTimeout(loadWindows, time));
  }

  const act = (action) => attempt(action).then(look);

  const open = (app) => act(() => backend.openWindow(id.value, app));

  const close = (app) => act(() => backend.closeApp(id.value, app));

  const closeAll = () => act(() => backend.closeAllApps(id.value));

  // Keeps an app on the desktop or in the dock, or takes it away there.
  const keep = (app, place, kept) =>
    attempt(async () => {
      await backend.keepApp(id.value, app, place, kept);
      await loadApps();
    });

  // The dock shows the new order at once.
  const arrange = (names) =>
    attempt(async () => {
      apps.value = apps.value.map((app) => {
        const place = names.indexOf(app.package);
        return place < 0 ? app : { ...app, dock: place };
      });
      await backend.arrangeDock(id.value, names);
      await loadApps();
    });

  async function readNetwork() {
    try {
      online.value = await backend.isOnline(id.value);
    } catch (error) {
      console.warn("The network is not known", error);
    }
  }

  // An app that is closed with its X also leaves the recent ones.
  function happened(what) {
    if (what === "wallpaper") readWallpaper(id.value);
    else if (what === "network") readNetwork();
    else if (what === "left") onLeft();
    else if (what === "locked") onLocked();
    else if (ready.value) loadWindows();
  }
  async function follow() {
    clearTimeout(followTimer);
    try {
      await backend.followDesktop(id.value, happened);
    } catch (error) {
      console.warn("The desktop is not followed", error);
    }
    if (ready.value) followTimer = setTimeout(follow, RETRY_PAUSE);
  }

  watch(
    ready,
    (now) => {
      clearTimeout(followTimer);
      if (!now) return;
      loadApps();
      look();
      follow();
      readNetwork();
    },
    { immediate: true },
  );

  // A tap on Android's picture can open, close or move a window.
  let from = null;
  const inAndroid = ({ target }) => target instanceof HTMLCanvasElement;
  function pressed(event) {
    from = inAndroid(event) ? event : null;
  }
  function tapped(event) {
    if (!inAndroid(event)) return;
    if (from && Math.hypot(event.clientX - from.clientX, event.clientY - from.clientY) > 3) stale.value = true;
    look();
  }
  let stopListening = () => {};
  onMounted(async () => {
    document.addEventListener("pointerdown", pressed);
    document.addEventListener("pointerup", tapped);
    stopListening = await backend.onApplicationsChanged(() => ready.value && loadApps());
  });
  onUnmounted(() => {
    document.removeEventListener("pointerdown", pressed);
    document.removeEventListener("pointerup", tapped);
    timers.forEach(clearTimeout);
    clearTimeout(retryTimer);
    clearTimeout(followTimer);
    stopListening();
  });

  return {
    apps, windows, stale, online, front, docked, appOf, isOpen, loadApps, loadWindows, open, keep, arrange, close, closeAll, act,
  };
}
