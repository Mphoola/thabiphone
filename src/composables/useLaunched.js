import { onMounted, onUnmounted, watch } from "vue";

import { getLock, onOpenApp, openApplication, takeApp } from "../services/backend.js";

// How long Android may take to open its lock after the last touch or key.
const UNLOCK_TIME = 1000;

// Opens the app whose launcher on the Mac was used, once Android can do that.
// Rust keeps the wish until then.
export function useLaunched({ id, status, ready, desktop, toolbar, start, wake, attempt, tell }) {
  let stopWaiting = () => {};

  async function look() {
    if (!ready.value) return;
    try {
      const name = await takeApp();
      if (name) attempt(() => open(name));
    } catch (error) {
      console.warn("The launchers are not followed", error);
    }
  }

  async function open(name) {
    stopWaiting();
    if (desktop.value) return toolbar.value.launch(name);
    if (!(await getLock(id.value))) return openApplication(id.value, name);
    tell("Unlock the phone to open the app.");
    waitFor(name);
  }

  // An upright phone shows Android's own lock, which tells nobody that it opens.
  // Only what the person does can open it, so only then it is asked.
  function waitFor(name) {
    const listening = new AbortController();
    const { signal } = listening;
    let timer;
    stopWaiting = () => {
      clearTimeout(timer);
      listening.abort();
    };
    async function ask() {
      const locked = await getLock(id.value).catch(() => true);
      if (locked || signal.aborted) return;
      stopWaiting();
      attempt(() => openApplication(id.value, name));
    }
    function used() {
      clearTimeout(timer);
      timer = setTimeout(ask, UNLOCK_TIME);
    }
    for (const sign of ["pointerup", "keyup"]) window.addEventListener(sign, used, { capture: true, signal });
  }

  async function asked() {
    if (status.value === "stopped") start();
    else if (status.value === "paused") await wake();
    look();
  }

  watch(ready, look);
  watch(id, () => stopWaiting());
  let listening;
  onMounted(() => {
    listening = onOpenApp(asked);
    look();
  });
  onUnmounted(() => {
    listening.then((stop) => stop());
    stopWaiting();
  });
}
