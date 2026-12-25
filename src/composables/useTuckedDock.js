import { computed, onMounted, onUnmounted, ref } from "vue";

// Where the pointer brings the dock, and how far it may go before the dock leaves.
const EDGE = 6;
const AWAY = 90;

// The dock makes room while `covered()` tells that an app fills the screen, and
// comes back when the pointer is at the lower edge.
export function useTuckedDock(covered) {
  const near = ref(false);
  const tucked = computed(() => covered() && !near.value);

  function moved({ clientY, buttons }) {
    // Not in the middle of a drag inside the app.
    if (buttons !== 0) return;
    const distance = innerHeight - clientY;
    if (distance <= EDGE) near.value = true;
    else if (distance > AWAY) near.value = false;
  }

  onMounted(() => document.addEventListener("pointermove", moved));
  onUnmounted(() => document.removeEventListener("pointermove", moved));
  return { tucked };
}
