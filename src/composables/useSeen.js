import { onMounted, onUnmounted, watch } from "vue";

import { phoneSeen } from "../services/backend.js";

const SIGNS = ["pointermove", "pointerdown", "keydown", "wheel"];
// A person who sent Android to sleep can still move the mouse.
const CLEAR_SIGNS = ["pointerdown", "keydown"];

// Android rests while the window is minimized, and after a while without use, if the settings say so.
// The first sign of the person wakes it.
export function useSeen({ id, running, paused, asleep, attempt }) {
  const tell = () => asleep.value || attempt(() => phoneSeen(id.value, !document.hidden));
  watch(running, (now) => {
    if (now && document.hidden) tell();
  });
  onMounted(() => document.addEventListener("visibilitychange", tell));
  onUnmounted(() => document.removeEventListener("visibilitychange", tell));

  const wake = () => attempt(() => phoneSeen(id.value, true));
  // Nothing listens while Android runs.
  watch([paused, asleep], ([isPaused, isAsleep], before, onCleanup) => {
    if (!isPaused && !isAsleep) return;
    const listening = new AbortController();
    const woken = (event) => {
      // It is only meant to wake Android, and not for what lies below.
      if (isAsleep) {
        event.preventDefault();
        event.stopPropagation();
      }
      if (!isPaused || isModifier(event)) return;
      listening.abort();
      wake();
    };
    const signs = isAsleep ? CLEAR_SIGNS : SIGNS;
    for (const sign of signs) window.addEventListener(sign, woken, { capture: true, signal: listening.signal });
    onCleanup(() => listening.abort());
  }, { immediate: true });
  return { wake };
}

const isModifier = ({ key }) => ["Meta", "Control", "Alt", "Shift"].includes(key);
