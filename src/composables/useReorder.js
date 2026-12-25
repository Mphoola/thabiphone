import { onUnmounted, ref } from "vue";

// A click may move a little before it is a drag.
const STEP = 6;

// Moves an app in the dock with the pointer. The app follows the pointer, and a
// line shows where it goes. `names()` are those that can move, in their order.
export function useReorder({ group, names, onArrange }) {
  // The app that is dragged, how far, and where the line is.
  const dragged = ref(null);
  let start = null;
  let order = null;
  let moved = false;

  const buttonOf = (name) => group.value.querySelector(`[data-name="${CSS.escape(name)}"]`);

  function pointerdown(event) {
    moved = false;
    const name = event.target.closest("[data-name]")?.dataset.name;
    if (start || event.button !== 0 || event.ctrlKey || !names().includes(name)) return;
    start = { name, x: event.clientX, pointer: event.pointerId };
  }

  function pointermove(event) {
    if (event.pointerId !== start?.pointer) return;
    const offset = event.clientX - start.x;
    if (!moved) {
      if (Math.abs(offset) < STEP) return;
      moved = true;
      buttonOf(start.name).setPointerCapture(event.pointerId);
      window.addEventListener("keydown", keydown, true);
    }
    // The place in the layout does not change while the app follows the pointer.
    const x = event.clientX - group.value.getBoundingClientRect().left;
    const others = names().filter((name) => name !== start.name);
    const buttons = others.map(buttonOf);
    const place = buttons.filter((button) => button.offsetLeft + button.offsetWidth / 2 < x).length;
    order = others.toSpliced(place, 0, start.name);
    const same = order.every((name, index) => name === names()[index]);
    if (same) order = null;
    const next = buttons[place];
    const last = buttons.at(-1);
    const line = next ? next.offsetLeft - 2 : last?.offsetLeft + last?.offsetWidth + 1;
    dragged.value = { name: start.name, offset, line: same ? null : line };
  }

  function stop() {
    window.removeEventListener("keydown", keydown, true);
    start = null;
    order = null;
    dragged.value = null;
  }
  function pointerup(event) {
    if (event.pointerId !== start?.pointer) return;
    const { name } = start;
    const next = order;
    stop();
    if (next) onArrange(next, name);
  }
  function keydown(event) {
    if (event.key !== "Escape") return;
    event.preventDefault();
    event.stopImmediatePropagation();
    stop();
  }
  // The end of a drag is no click on the app.
  function click(event) {
    if (!moved) return;
    moved = false;
    event.preventDefault();
    event.stopPropagation();
  }
  onUnmounted(stop);

  return { dragged, listeners: { pointerdown, pointermove, pointerup, pointercancel: stop }, click };
}
