import { onMounted, onUnmounted, watch } from "vue";

import { shapePhone } from "../services/backend.js";
import { isTurned } from "./useFrames.js";

// Long enough for the person to finish dragging an edge.
const RESIZE_PAUSE = 250;

// Keeps the window in the shape of Android's screen, also after it turned.
export function usePhoneShape({ screen, device, desktop, onError }) {
  let timer;

  function shape() {
    // An unknown one would be taken for upright, and the window would jump.
    if (!device.value) return;
    const turned = desktop.value || isTurned(screen.rotation);
    shapePhone({ turned, desktop: desktop.value, height: window.innerHeight }).catch(onError);
  }

  function resized() {
    clearTimeout(timer);
    timer = setTimeout(shape, RESIZE_PAUSE);
  }

  onMounted(() => {
    window.addEventListener("resize", resized);
    // The title bar takes a part of the height that a new window was given.
    shape();
  });
  onUnmounted(() => {
    window.removeEventListener("resize", resized);
    clearTimeout(timer);
  });
  watch([() => screen.rotation, desktop, () => Boolean(device.value)], shape);
}
