import { computed, shallowReactive, watch } from "vue";

import { getWallpaper } from "../services/backend.js";

// What each desktop showed last. The start screen and the recent apps lie on it.
const known = shallowReactive(new Map());

// Reads it again after the person has chosen another one.
export async function readWallpaper(device) {
  try {
    known.set(device, await getWallpaper(device));
  } catch (error) {
    console.warn("The wallpaper is not known", error);
    known.set(device, null);
  }
}

// Tells the wallpaper of `device()`: undefined as long as it is not known, and
// null without a copy.
export function useWallpaper(device) {
  watch(
    device,
    (id) => {
      if (id && !known.has(id)) readWallpaper(id);
    },
    { immediate: true },
  );
  return computed(() => (device() ? known.get(device()) : null));
}
