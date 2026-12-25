import { onMounted, onUnmounted, ref, watch } from "vue";

import { isFullscreen, rotateDevice, setFullscreen } from "../services/backend.js";
import { isTurned } from "./useFrames.js";

const REST_PAUSE = 3000;

// Full screen shows Android, and the tools whenever the pointer moves. The computer's screen is wide, so Android is
// turned for it, and turned back afterwards. A desktop is wide already.
export function useFullscreen({ fullscreen, mini, id, canvas, toolbar, screen, running, desktop, attempt }) {
  const resting = ref(false);
  const barShown = ref(false);
  // The device that was turned here, and not by the person or an app.
  let turned = null;
  let timer;

  const read = () => attempt(async () => (fullscreen.value = await isFullscreen()));
  const toggle = () =>
    !mini.value &&
    attempt(async () => {
      canvas.value.focus();
      await setFullscreen(!fullscreen.value);
    });

  function wake() {
    clearTimeout(timer);
    resting.value = false;
    barShown.value = true;
    timer = setTimeout(() => {
      resting.value = true;
      barShown.value = false;
    }, REST_PAUSE);
  }

  const moved = () => fullscreen.value && wake();

  // Android gets every other key, also Tab and Escape. The whole window listens,
  // because the focus can be on nothing.
  function keydown(event) {
    // Opens the menu of an app in the dock.
    if (event.key === "F10" && event.shiftKey) return;
    // The browser closes these with Escape, and gives the focus back.
    if (event.key === "Escape" && event.target.closest?.("[popover], dialog")) return;
    const outside = !canvas.value.contains(event.target);
    if (event.key === "F11") toggle();
    else if (event.key === "F10") toolbar.value?.focus();
    else if (event.key === "Escape" && outside) canvas.value.focus();
    else return;
    event.preventDefault();
    event.stopPropagation();
  }

  async function turn() {
    if (desktop.value) return;
    if (fullscreen.value && running.value && screen.pictured && !isTurned(screen.rotation)) {
      const device = id.value;
      if (await rotateDevice(device, "landscape")) turned = device;
    } else if (!fullscreen.value && turned !== null) {
      const device = turned;
      turned = null;
      if (running.value && device === id.value && isTurned(screen.rotation)) {
        await rotateDevice(device, "portrait");
      }
    }
  }

  watch(fullscreen, (now) => {
    clearTimeout(timer);
    resting.value = false;
    barShown.value = false;
    if (now) wake();
  });
  // Android can also start while the window is in full screen already.
  watch([fullscreen, () => screen.pictured], () => attempt(turn));

  onMounted(() => {
    read();
    // The window has its own button and shortcut for full screen too.
    window.addEventListener("resize", read);
    window.addEventListener("keydown", keydown, true);
  });
  onUnmounted(() => {
    window.removeEventListener("resize", read);
    window.removeEventListener("keydown", keydown, true);
    clearTimeout(timer);
  });

  return { resting, barShown, toggle, moved };
}
