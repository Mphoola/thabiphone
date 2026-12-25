import { computed, ref, watch } from "vue";

import * as backend from "../services/backend.js";

const TRIES = 10;
const PAUSE = 150;

// Android's screen lock. `lock` is null while it is open, and otherwise the
// kind of code that Android wants. An upright phone shows Android's own page.
export function useLock({ id, running, desktop, screen, changing, attempt }) {
  const lock = ref(null);
  const known = ref(false);
  const wanted = computed(() => running.value && desktop.value);

  // What Android asked for before. It asks for the same again.
  let usual = null;

  async function look() {
    // Android's own page must not be seen while it answers.
    if (usual && known.value && wanted.value) lock.value = usual;
    const kind = await backend.getLock(id.value);
    if (!wanted.value) return;
    lock.value = kind;
    usual = kind ?? usual;
  }

  // The splash stays until Android has answered. One that had a code can still
  // be on its way to asking for it.
  async function begin() {
    const expected = await backend.expectsLock(id.value).catch(() => false);
    try {
      for (let tries = expected ? TRIES : 1; tries > 0 && wanted.value; tries -= 1) {
        await look();
        if (lock.value) break;
        if (tries > 1) await new Promise((resolve) => setTimeout(resolve, PAUSE));
      }
    } finally {
      known.value = true;
    }
  }

  watch(
    wanted,
    (now) => {
      known.value = false;
      lock.value = null;
      if (now) attempt(begin);
    },
    { immediate: true },
  );

  // Android draws its desktop only after the right code.
  function opened() {
    if (screen.pictured) lock.value = null;
    else watch(() => screen.pictured, () => (lock.value = null), { once: true });
  }

  const answered = computed(() => known.value || !desktop.value);

  return {
    lock,
    known: answered,
    // The way in or out fills the window, without any bar.
    covered: computed(
      () => !running.value || !answered.value || Boolean(lock.value) || !screen.pictured || changing.value,
    ),
    look,
    opened,
  };
}
