import { onUnmounted, ref } from "vue";

const PAUSE = 500;
// Long enough to go over the gap onto the label itself.
const LEAVE = 120;

// The name above a button of the dock: after a short rest of the pointer, at once
// from one button to the next, and for the keyboard. Buttons have a `data-label`.
export function useDockLabel() {
  const label = ref(null);
  let timer;

  function show(button, pause) {
    clearTimeout(timer);
    timer = setTimeout(
      () => {
        const { left, width, top } = button.getBoundingClientRect();
        if (width > 0) label.value = { text: button.dataset.label, x: left + width / 2, y: top };
      },
      label.value ? 0 : pause,
    );
  }
  function drop() {
    clearTimeout(timer);
    label.value = null;
  }
  function leave() {
    clearTimeout(timer);
    timer = setTimeout(drop, LEAVE);
  }
  const stay = () => clearTimeout(timer);

  const buttonOf = ({ target }) => target.closest("[data-label]");
  const listeners = {
    pointerover: (event) => {
      const button = buttonOf(event);
      if (button && event.buttons === 0) show(button, PAUSE);
    },
    pointerout: (event) => buttonOf(event) && leave(),
    // Whoever presses a button knows what it is.
    pointerdown: drop,
    focusin: (event) => {
      const button = buttonOf(event);
      if (button?.matches(":focus-visible")) show(button, 0);
    },
    focusout: drop,
    keydown: (event) => event.key === "Escape" && drop(),
  };
  onUnmounted(() => clearTimeout(timer));

  return { label, listeners, stay, leave, drop };
}
