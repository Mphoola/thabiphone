import { computed, onUnmounted, ref } from "vue";

import * as backend from "../services/backend.js";
import { photographScreen } from "./useWindowPictures.js";

// How long a slow app may take to draw itself in another size.
const PAUSE = 1500;
// Android's title bar, in parts of the height of a desktop.
const TITLE = 1 / 14;
// The edge of a window, in the picture's pixels.
const MARGIN = 2;
const PARTS = 8;
const LINE = 1 / 28;

// How many columns at the right (or left) of a picture hold nothing but one colour.
function emptyColumns({ data, width, height }, [left, top, right, bottom], fromRight) {
  const at = (x, y) => (y * width + x) * 4;
  const start = fromRight ? right - 1 : left;
  const step = fromRight ? -1 : 1;
  const first = at(start, bottom - 1);
  const last = Math.min(bottom, height);
  for (let count = 0; count < right - left; count += 1) {
    for (let y = top; y < last; y += 1) {
      const pixel = at(start + step * count, y);
      const other = [0, 1, 2].some((part) => Math.abs(data[pixel + part] - data[first + part]) > 6);
      if (other) return count;
    }
  }
  return right - left;
}

// Whether an app has drawn only the left part of its window. An app that has
// little to show is empty at both sides, or everywhere.
export function isPartlyEmpty(picture, [left, top, right, bottom]) {
  const inside = [left + MARGIN, top, right - MARGIN, bottom - MARGIN];
  const width = right - left;
  const after = emptyColumns(picture, inside, true);
  if (after < width / PARTS || after >= width - 2 * MARGIN) return false;
  return after > 2 * emptyColumns(picture, inside, false) + width / PARTS;
}

// Whether exactly the height that a window has gained is empty. Many apps have
// little to show, so an empty lower part alone tells nothing.
export function isEmptyBelow({ data, width, height }, [left, top, right, bottom], gained) {
  if (gained < (bottom - top) / PARTS) return false;
  // Android's own line for gestures lies at the lower edge.
  const last = Math.min(bottom, height) - Math.ceil(height * LINE);
  const at = (x, y) => (y * width + x) * 4;
  const first = at(left + MARGIN, last);
  for (let y = last; y > bottom - gained * 0.9; y -= 1) {
    for (let x = left + MARGIN; x < right - MARGIN; x += 1) {
      const pixel = at(x, y);
      if ([0, 1, 2].some((part) => Math.abs(data[pixel + part] - data[first + part]) > 6)) return false;
    }
  }
  return true;
}

// Some apps, such as Facebook Lite, look at their size only when they start. In
// a window that has grown, they leave the rest empty. Only apps that stay upright
// do that. Android then builds the app again where it was, once after a change of
// the size. While the person may be writing or listening, it waits for a button.
export function useFitting({ id, size, front, loadWindows, appOf, act }) {
  const misfit = ref(null);
  const offered = computed(() => (front.value?.task === misfit.value ? appOf(front.value) : null));
  let timer;

  // After the size of a window has changed. `before` is the window as it was.
  function watchSize(before) {
    misfit.value = null;
    clearTimeout(timer);
    timer = setTimeout(() => look(before), PAUSE);
  }

  async function look(before) {
    try {
      await loadWindows();
      const window = front.value;
      if (!window || !(await isMisfit(window, before))) return;
      if (front.value?.task !== window.task) return;
      const app = appOf(window);
      const waits = !app || (await backend.isBusy(id.value));
      if (waits || !(await refresh(window, app))) misfit.value = window.task;
    } catch (error) {
      // The app only keeps its old size then.
      console.warn("The size of the app is not checked", error);
    }
  }

  async function isMisfit(window, before) {
    const picture = await photographScreen(id.value, size.value);
    if (!picture) return false;
    const { image, scale } = picture;
    const [left, top, right, bottom] = window.bounds;
    const inside = [left, top + size.value[1] * TITLE, right, bottom].map((edge) => Math.round(edge * scale));
    const gained = before.task === window.task ? bottom - top - (before.bounds[3] - before.bounds[1]) : 0;
    const empty = isPartlyEmpty(image, inside) || isEmptyBelow(image, inside, gained * scale);
    return empty && backend.staysUpright(id.value, window.task);
  }

  async function refresh(window, app) {
    let done = true;
    await act(async () => (done = await backend.refreshWindow(id.value, window.task, app.activity)));
    return done;
  }

  // An app that Android cannot build again starts from its beginning.
  async function fit() {
    const window = front.value;
    const app = offered.value;
    misfit.value = null;
    if (!(await refresh(window, app))) act(() => backend.fitWindow(id.value, window.task, app.activity));
  }
  const leave = () => (misfit.value = null);
  onUnmounted(() => clearTimeout(timer));

  return { offered, watchSize, fit, leave };
}
