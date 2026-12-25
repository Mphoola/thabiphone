import { watch } from "vue";

import * as backend from "../services/backend.js";

const store = (id) => `windows:${id}`;

// What the person does with open windows. Where a window was before it filled the
// screen is remembered here, also over a quick start, because Android forgets it.
export function useWindows({ id, windows, front, appOf, act, open, onSize }) {
  let places = JSON.parse(localStorage.getItem(store(id.value)) ?? "{}");

  watch(windows, (list) => {
    const kept = list.map(({ task, bounds, maximized }) => [task, maximized ? places[task] : bounds]);
    places = Object.fromEntries(kept.filter(([, bounds]) => bounds));
    localStorage.setItem(store(id.value), JSON.stringify(places));
  });

  const activityOf = (window) => appOf(window)?.activity ?? null;
  const size = (window, action) => act(action).then(() => onSize(window));
  const restore = (window) =>
    size(window, () => backend.restoreWindow(id.value, window.task, activityOf(window), places[window.task] ?? null));
  const toggle = (window) =>
    window.maximized
      ? restore(window)
      : size(window, () => backend.maximizeWindow(id.value, window.task, activityOf(window)));
  const minimize = (window) => act(() => backend.minimizeWindow(id.value, window.task));

  // The edge stays where the person has let it go, until Android tells its own.
  function resize(window, bounds) {
    windows.value = windows.value.map((one) => (one.task === window.task ? { ...one, bounds } : one));
    size(window, () => backend.resizeWindow(id.value, window.task, bounds));
  }

  // The dock opens an app, brings it to the front, or puts it away from there.
  const choose = (app) =>
    front.value?.package === app.package ? minimize(front.value) : open(app);

  return { restore, toggle, minimize, resize, choose };
}
