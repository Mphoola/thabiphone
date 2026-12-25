import { onMounted, onUnmounted } from "vue";

import { bringBack } from "../services/backend.js";
import { BACK, BAR, placeOf } from "./useWindowEdges.js";

// How long Android may take to put an app away after Back.
const LONGEST = 1500;

// Android puts an app away when Back finds nothing in it to go back to, which
// looks as if it were minimized. Here it stays. An app decides by itself what Back
// does inside of it, and Android tells nobody before, so this can only be undone.
export function useBack({ id, size, front, appOf, act, isHidden, isFirst }) {
  let last = null;

  function wentBack() {
    const window = front.value;
    last = window && { app: appOf(window), task: window.task, framed: window.framed, time: Date.now() };
  }

  // Android's word that the front app is gone.
  function left() {
    const { app, task, framed, time } = last ?? {};
    last = null;
    if (!app || Date.now() - time >= LONGEST) return;
    isFirst(task);
    act(() => bringBack(id.value, app, framed));
  }

  const isScreen = ({ target }) => target instanceof HTMLCanvasElement;
  function released(event) {
    const window = front.value;
    if (!window?.framed || isHidden(window) || !isScreen(event)) return;
    const { x, y } = placeOf(event, size.value);
    const [from, top] = window.bounds;
    if (x >= from && x < from + BACK && y >= top && y < top + BAR) wentBack();
  }
  function keydown(event) {
    if (event.key !== "Escape" || !isScreen(event)) return;
    wentBack();
    // The windows are read again, as after a tap.
    act(async () => {});
  }

  onMounted(() => {
    document.addEventListener("pointerup", released, true);
    document.addEventListener("keydown", keydown, true);
  });
  onUnmounted(() => {
    document.removeEventListener("pointerup", released, true);
    document.removeEventListener("keydown", keydown, true);
  });

  return { wentBack, left };
}
