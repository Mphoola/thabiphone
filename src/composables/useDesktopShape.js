import { onMounted, onUnmounted, watch } from "vue";

import { shapeDesktop } from "../services/backend.js";

// Longer than the window needs to come to rest, also after `usePhoneShape`.
const REST = 600;

// Gives a desktop the shape of the window, so that its wallpaper also fills a
// maximized one. Android's own screen has the shape of the computer's.
export function useDesktopShape({ id, box, device, ready, mini, attempt }) {
  let observer;
  let timer;
  let last = null;

  function fit() {
    // The small window has the same shape already.
    if (mini.value) return;
    const { clientWidth: width, clientHeight: height } = box.value;
    const shape = `${id.value} ${(width / height).toFixed(3)}`;
    if (!ready.value || width === 0 || height === 0 || shape === last) return;
    last = shape;
    attempt(async () => {
      const size = await shapeDesktop(id.value, { width, height });
      if (device.value && size.some((side, index) => side !== device.value.size[index])) device.value.size = size;
    });
  }

  function rest() {
    clearTimeout(timer);
    timer = setTimeout(fit, REST);
  }

  watch(ready, (now) => {
    last = null;
    if (now) fit();
  });
  onMounted(() => {
    observer = new ResizeObserver(rest);
    observer.observe(box.value);
  });
  onUnmounted(() => {
    observer.disconnect();
    clearTimeout(timer);
  });
}
