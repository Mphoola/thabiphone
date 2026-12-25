import { onMounted, onUnmounted, ref, watch } from "vue";

import { placeGlass } from "../services/backend.js";

// Longer than the dock needs to come back.
const SLIDE = 250;

// Lets the system blur Android's picture behind an element, where the picture
// lies outside of the page. Elsewhere the page does it itself, with CSS.
export function useGlass(element, hidden) {
  const native = ref(false);
  let observer;
  let timer;
  let gone = false;

  async function place() {
    clearTimeout(timer);
    const box = element.value?.getBoundingClientRect();
    const shown = !gone && !hidden() && box?.width > 0;
    const { x, y, width, height } = box ?? {};
    const radius = shown && Number.parseFloat(getComputedStyle(element.value).borderRadius);
    try {
      await placeGlass(shown ? { x, y, width, height, radius: radius || 0 } : null);
      native.value = true;
    } catch {
      native.value = false;
      observer?.disconnect();
    }
  }

  watch(hidden, (now) => {
    clearTimeout(timer);
    if (now) place();
    else timer = setTimeout(place, SLIDE);
  });
  onMounted(() => {
    observer = new ResizeObserver(place);
    observer.observe(element.value);
    observer.observe(document.documentElement);
  });
  onUnmounted(() => {
    gone = true;
    observer.disconnect();
    place();
  });

  return { native };
}
