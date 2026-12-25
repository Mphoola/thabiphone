import { computed, onMounted, onUnmounted, ref, watch } from "vue";

import * as backend from "../services/backend.js";
import { useSeen } from "./useSeen.js";

// Lock, sleep, restart and shut down. `look` covers the desktop if Android
// asks for a code, and `restart` starts Android from the beginning.
export function usePower({ id, running, paused, ready, look, restart, attempt }) {
  // From the wish to sleep until Android is back.
  const asleep = ref(false);
  // What the person is asked first: `{ title, text, action, run }`, or null.
  const question = ref(null);
  const { wake } = useSeen({ id, running, paused, asleep, attempt });

  const noCode = {
    title: "This phone has no screen lock yet",
    text: "Choose a PIN, a password or a pattern in Android first. Then you can lock the phone here.",
    action: "Choose a screen lock",
    run: () => attempt(() => backend.chooseCode(id.value)),
  };
  const unsaved = {
    title: "Restart the phone?",
    text: "Android starts from the beginning, which can take a minute. Apps lose what they have not saved.",
    action: "Restart",
    run: () => restart(id.value),
  };
  const working = {
    title: "Something is still running",
    text: "Sound, downloads, installations and recordings stop while the phone sleeps.",
    action: "Sleep anyway",
    run: () => fallAsleep(),
  };

  const lock = () =>
    attempt(async () => {
      if (await backend.lockDevice(id.value)) await look();
      else question.value = noCode;
    });

  // Dark at once, although Android needs a moment.
  function fallAsleep(anyway = true) {
    asleep.value = true;
    return attempt(async () => {
      try {
        if (!anyway && (await backend.isWorking(id.value))) {
          asleep.value = false;
          question.value = working;
        } else await backend.sleepDevice(id.value);
      } catch (error) {
        asleep.value = false;
        throw error;
      }
    });
  }

  // The sign-in page is there before the desktop could show.
  watch(paused, async (now) => {
    if (now || !asleep.value) return;
    if (running.value) await attempt(look);
    asleep.value = false;
  });

  const actions = computed(() => [
    [
      { label: "Lock", icon: "lock", run: lock },
      { label: "Sleep", icon: "sleep", run: () => fallAsleep(false) },
    ],
    [
      { label: "Restart", icon: "restart", run: () => (question.value = unsaved) },
      { label: "Shut down", icon: "power", run: () => attempt(backend.closePhone) },
    ],
  ]);

  // Control, Command and L. The one with Q locks the Mac itself.
  function onKey(event) {
    if (!event.metaKey || !event.ctrlKey || event.key.toLowerCase() !== "l") return;
    event.preventDefault();
    if (ready.value && !event.repeat && !asleep.value) lock();
  }
  onMounted(() => window.addEventListener("keydown", onKey));
  onUnmounted(() => window.removeEventListener("keydown", onKey));

  return { wake, asleep, question, actions };
}
