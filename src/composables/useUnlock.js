import { computed, onUnmounted, ref } from "vue";

import { openLock, unlock } from "../services/backend.js";

export const NAMES = { pin: "PIN", password: "password", pattern: "pattern" };

// Gives Android a code and tells what it says. `onAgain` comes when Android
// takes the next one.
export function useUnlock({ id, kind, onOpened, onFailed, onAgain }) {
  const checking = ref(false);
  const wrong = ref(false);
  // The seconds for which Android refuses every code.
  const wait = ref(0);
  let timer;

  const hint = computed(() => {
    if (wait.value > 0) {
      return `Too many tries. Try again in ${wait.value} ${wait.value === 1 ? "second" : "seconds"}.`;
    }
    if (wrong.value) return `That ${NAMES[kind]} is not right. Try again.`;
    return kind === "pattern" ? "Draw your pattern" : "";
  });

  function count(seconds) {
    clearInterval(timer);
    wait.value = seconds ?? 0;
    if (wait.value === 0) return;
    const end = Date.now() + seconds * 1000;
    timer = setInterval(() => {
      wait.value = Math.max(0, Math.ceil((end - Date.now()) / 1000));
      if (wait.value > 0) return;
      clearInterval(timer);
      wrong.value = false;
      onAgain();
    }, 1000);
  }

  // Android's page gets ready while the person begins to type.
  const ready = openLock(id).then((lock) => (lock ? count(lock.wait) : onOpened()), onFailed);

  async function send(code) {
    if (checking.value || wait.value > 0) return;
    checking.value = true;
    wrong.value = false;
    try {
      await ready;
      const lock = await unlock(id, code);
      if (!lock) return onOpened();
      wrong.value = true;
      count(lock.wait);
    } catch (error) {
      if (error.kind === "not_a_code") wrong.value = true;
      else onFailed(error);
    }
    checking.value = false;
  }

  onUnmounted(() => clearInterval(timer));
  return { checking, wrong, wait, hint, send };
}
