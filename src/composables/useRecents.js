import { computed, ref } from "vue";

import { useWindowPictures } from "./useWindowPictures.js";

// The cards of the recent apps, with a picture of each window.
export function useRecents({ id, windows, size, appOf, loadWindows, closeAll }) {
  const { pictures, photograph } = useWindowPictures(id);
  const recentsShown = ref(false);

  // Only for the recent apps, so nothing waits for it.
  const remember = () => photograph(windows.value, size.value).catch((error) => console.warn("No picture", error));

  const cards = computed(() =>
    windows.value
      .map((window) => ({ window, app: appOf(window), picture: pictures.get(window.task) }))
      .filter((card) => card.app),
  );

  async function showRecents() {
    recentsShown.value = !recentsShown.value;
    if (!recentsShown.value) return;
    await loadWindows();
    remember();
  }

  // For what leads away from them.
  function leaveRecents() {
    recentsShown.value = false;
    remember();
  }

  // The desktop is all that is left then.
  function closeEverything() {
    recentsShown.value = false;
    closeAll();
  }

  return { recentsShown, cards, showRecents, leaveRecents, closeEverything };
}
