import { ref, watch } from "vue";

import { isKeyboardShown, showKeyboard } from "../services/backend.js";

// Whether Android shows its keyboard on the screen.
export function useKeyboard({ id, attempt }) {
  const keyboard = ref(false);

  watch(id, () => attempt(async () => (keyboard.value = await isKeyboardShown(id.value))), { immediate: true });

  // The switch moves at once, and back if Android refuses.
  const toggleKeyboard = () =>
    attempt(async () => {
      const wish = !keyboard.value;
      keyboard.value = wish;
      try {
        await showKeyboard(id.value, wish);
      } catch (error) {
        keyboard.value = !wish;
        throw error;
      }
    });

  return { keyboard, toggleKeyboard };
}
