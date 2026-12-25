import { defineStore } from "pinia";
import { ref } from "vue";

import { getEngineStatus, getPlatformInfo } from "../services/backend.js";

export const usePlatformStore = defineStore("platform", () => {
  const info = ref(null);
  const engine = ref(null);
  const error = ref(null);

  async function load() {
    // One failing answer must not hide the other.
    const [platform, status] = await Promise.allSettled([getPlatformInfo(), getEngineStatus()]);
    info.value = platform.value ?? null;
    engine.value = status.value ?? null;
    error.value = platform.reason ?? status.reason ?? null;
  }

  return { info, engine, error, load };
});
