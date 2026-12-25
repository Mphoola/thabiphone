import { ref, watch } from "vue";

import { prepareDesktop } from "../services/backend.js";

// Usually there is nothing to change, and Rust answers at once.
const SHORT = 100;

// Lets Android take the shape of the device once it runs. `changing` tells that
// Android starts again for it, which only a new shape needs. `prepared` tells that it is done.
export function useDesktopChange({ id, running, renew, attempt }) {
  const changing = ref(false);
  const prepared = ref(false);

  async function prepare() {
    const timer = setTimeout(() => (changing.value = true), SHORT);
    await attempt(() => prepareDesktop(id.value));
    clearTimeout(timer);
    if (changing.value && running.value) renew();
    changing.value = false;
    prepared.value = true;
  }

  watch(
    running,
    (now) => {
      prepared.value = false;
      if (now) prepare();
    },
    { immediate: true },
  );

  return { changing, prepared };
}
