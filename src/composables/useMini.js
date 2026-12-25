import { onMounted, onUnmounted, ref } from "vue";

import { setMini } from "../services/backend.js";
import { isTurned } from "./useFrames.js";

// The phone's window as a small one above all others, with nothing but Android's
// picture. Rust remembers the size and the place from before.
export function useMini({ canvas, device, screen, desktop, fullscreen, attempt, tell }) {
  const mini = ref(false);

  const change = (wanted) =>
    attempt(async () => {
      const [width, height] = device.value.size;
      await setMini({
        mini: wanted,
        turned: desktop.value || isTurned(screen.rotation),
        desktop: desktop.value,
        shape: Math.min(width, height) / Math.max(width, height),
        height: window.innerHeight,
      });
      mini.value = wanted;
      canvas.value?.focus();
    });

  function enter() {
    if (fullscreen.value) tell("Leave full screen first.");
    else change(true);
  }
  const leave = () => change(false);

  // Before Android gets it as Back.
  function keydown(event) {
    if (!mini.value || event.key !== "Escape") return;
    event.preventDefault();
    event.stopImmediatePropagation();
    if (!event.repeat) leave();
  }
  onMounted(() => window.addEventListener("keydown", keydown, true));
  onUnmounted(() => window.removeEventListener("keydown", keydown, true));

  return { mini, enter, leave };
}
