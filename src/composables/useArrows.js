import { computed, onMounted, onUnmounted, reactive, ref, watch } from "vue";

import { coverArrows } from "../services/backend.js";
import { BACK, BAR, placeOf } from "./useWindowEdges.js";

// Where Android draws the arrow in a title bar, with a bit of the bar around it.
const ARROW = { left: 10, top: 8, width: 34, height: 36 };
const DRAG = 3;

const visible = (windows) => windows.filter((window) => window.visible);
const holds = ([left, top, right, bottom], x, y) => x >= left && x < right && y >= top && y < bottom;

// Android draws an arrow for Back in every title bar, also where an app has nothing
// to go back to. There it is painted over and takes no clicks. Android knows of many
// apps whether Back would leave them. Of the others, only one that nobody has used
// since it was opened is sure to be on its first page.
export function useArrows({ windows, front, size }) {
  const used = reactive(new Set());
  // While a window follows the pointer, nobody knows where its arrow is.
  const moving = ref(false);
  // Only where Rust draws the picture.
  const works = ref(true);
  let known = false;
  let grip = null;

  const isHidden = (window) =>
    works.value && window.visible && window.framed && (window.leaves ?? !used.has(window.task));

  const covers = computed(() => {
    if (moving.value) return [];
    const shown = visible(windows.value);
    return shown
      .filter((window, index) => {
        if (!isHidden(window)) return false;
        const left = window.bounds[0] + ARROW.left;
        const top = window.bounds[1] + ARROW.top;
        // Another window can lie over the arrow.
        return !shown
          .slice(0, index)
          .some(({ bounds: [from, over, to, under] }) =>
            left < to && left + ARROW.width > from && top < under && top + ARROW.height > over);
      })
      .map(({ bounds }) => ({
        x: (bounds[0] + ARROW.left) / size.value[0],
        y: (bounds[1] + ARROW.top) / size.value[1],
        width: ARROW.width / size.value[0],
        height: ARROW.height / size.value[1],
      }));
  });
  function read(list) {
    moving.value = false;
    // An app that was open before can be on any page.
    if (!known) list.forEach(({ task }) => used.add(task));
    known = true;
  }
  // At once, so that no arrow goes and comes back.
  watch(windows, read, { flush: "sync" });

  watch(
    () => JSON.stringify(covers.value),
    () => coverArrows(covers.value).catch(() => (works.value = false)),
  );
  const isScreen = ({ target }) => target instanceof HTMLCanvasElement;
  function down(event) {
    grip = null;
    if (!isScreen(event)) return;
    const { x, y } = placeOf(event, size.value);
    const window = visible(windows.value).find(({ bounds }) => holds(bounds, x, y));
    if (!window) return;
    const [left, top] = window.bounds;
    if (!window.framed || y >= top + BAR) used.add(window.task);
    else if (x < left + BACK && isHidden(window)) {
      event.target.focus();
      event.preventDefault();
      event.stopPropagation();
    } else grip = event;
  }
  function move(event) {
    if (grip && Math.hypot(event.clientX - grip.clientX, event.clientY - grip.clientY) > DRAG) moving.value = true;
  }
  const up = () => (grip = null);
  function keydown(event) {
    if (isScreen(event) && event.key !== "Escape" && !event.metaKey && front.value) used.add(front.value.task);
  }

  const listeners = { pointerdown: down, pointermove: move, pointerup: up, pointercancel: up, keydown };
  onMounted(() =>
    Object.entries(listeners).forEach(([name, listener]) => document.addEventListener(name, listener, true)),
  );
  onUnmounted(() => {
    Object.entries(listeners).forEach(([name, listener]) => document.removeEventListener(name, listener, true));
    coverArrows([]).catch(() => {});
  });

  // Back has found nothing in this app, so it is on its first page.
  const isFirst = (task) => used.delete(task);

  return { isHidden, isFirst };
}
