import { defineStore } from "pinia";
import { ref } from "vue";

import { getSettings, updateSettings } from "../services/backend.js";

const COLOR_SCHEMES = { system: "light dark", light: "light", dark: "dark" };

function applyTheme(theme) {
  document.querySelector('meta[name="color-scheme"]').content = COLOR_SCHEMES[theme];
}

export const useSettingsStore = defineStore("settings", () => {
  // Null until Rust has answered, so the interface never shows a guess.
  const theme = ref(null);
  const startLastDevice = ref(null);
  const pauseWhenMinimized = ref(null);
  const continueAndroid = ref(null);
  const developerMode = ref(null);
  const ecoMode = ref(null);
  const sleepAfterMinutes = ref(null);
  const sharedFolder = ref(null);
  const error = ref(null);

  async function run(request) {
    try {
      const settings = await request();
      theme.value = settings.theme;
      startLastDevice.value = settings.startLastDevice;
      pauseWhenMinimized.value = settings.pauseWhenMinimized;
      continueAndroid.value = settings.continueAndroid;
      developerMode.value = settings.developerMode;
      ecoMode.value = settings.ecoMode;
      sleepAfterMinutes.value = settings.sleepAfterMinutes;
      sharedFolder.value = settings.sharedFolder;
      error.value = null;
      applyTheme(settings.theme);
    } catch (caught) {
      error.value = caught;
    }
  }

  const load = () => run(getSettings);
  const save = (change) =>
    run(() =>
      updateSettings({
        theme: theme.value,
        startLastDevice: startLastDevice.value,
        pauseWhenMinimized: pauseWhenMinimized.value,
        continueAndroid: continueAndroid.value,
        developerMode: developerMode.value,
        ecoMode: ecoMode.value,
        sleepAfterMinutes: sleepAfterMinutes.value,
        sharedFolder: sharedFolder.value,
        ...change,
      }),
    );

  return {
    theme,
    startLastDevice,
    pauseWhenMinimized,
    continueAndroid,
    developerMode,
    ecoMode,
    sleepAfterMinutes,
    sharedFolder,
    error,
    load,
    save,
  };
});
