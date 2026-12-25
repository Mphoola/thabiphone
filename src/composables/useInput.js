import { onUnmounted } from "vue";

import { sendInput } from "../services/backend.js";

const MOUSE_FINGER = 0;
const WHEEL_FINGER = 9;
const WHEEL_PAUSE = 120;
const WHEEL_LINE = 40;
// Longer than Android waits before it opens the menu below a finger.
const HOLD = 550;

// Keys that Android gets by name. Everything printable is sent as text.
const NAMED_KEYS = new Set([
  "Enter",
  "Backspace",
  "Delete",
  "Tab",
  "ArrowUp",
  "ArrowDown",
  "ArrowLeft",
  "ArrowRight",
  "Home",
  "End",
  "PageUp",
  "PageDown",
]);
// With Command or Control, these edit text in Android too.
const EDITING_KEYS = new Set(["a", "c", "x", "z"]);

// Sends mouse, touch, trackpad and keyboard to a device.
export function useInput({ id, canvas, screen, onPaste, onError }) {
  let waiting = [];
  let sending = false;
  const fingers = new Set();
  let wheel = null;
  let wheelTimer;

  // One request at a time keeps the order. What happens meanwhile goes into
  // the next one, where only the last position of each finger matters.
  async function send(...inputs) {
    for (const input of inputs) {
      const last = waiting.at(-1);
      if (input.moved && last?.moved && last.finger === input.finger) waiting.pop();
      waiting.push(input);
    }
    if (sending) return;
    sending = true;
    try {
      while (waiting.length > 0) {
        const batch = waiting.map(({ moved, ...input }) => input);
        waiting = [];
        await sendInput(id.value, batch);
      }
    } catch (error) {
      waiting = [];
      onError(error);
    } finally {
      sending = false;
    }
  }

  const press = (key) => send({ type: "key", key, down: true }, { type: "key", key, down: false });

  function position(event) {
    const { left, top, width, height } = canvas.value.getBoundingClientRect();
    return { x: (event.clientX - left) / width, y: (event.clientY - top) / height };
  }

  const touch = (finger, { x, y }, down, moved = false) =>
    send({ type: "touch", finger, x, y, down, rotation: screen.rotation, moved });

  // A real touch screen gives each finger its own number; the mouse is one.
  const fingerOf = (event) =>
    event.pointerType === "touch" ? 1 + (event.pointerId % (WHEEL_FINGER - 1)) : MOUSE_FINGER;

  // The right button holds a finger there, which opens Android's menus.
  let holding = false;
  function hold(event) {
    if (holding || fingers.size > 0) return;
    const place = position(event);
    canvas.value.focus();
    liftWheel();
    holding = true;
    touch(MOUSE_FINGER, place, true);
    setTimeout(() => {
      holding = false;
      touch(MOUSE_FINGER, place, false);
    }, HOLD);
  }

  function pointerdown(event) {
    if (event.button === 2 || (event.button === 0 && event.ctrlKey)) hold(event);
    if (event.button !== 0 || event.ctrlKey || holding) return;
    canvas.value.focus();
    liftWheel();
    canvas.value.setPointerCapture(event.pointerId);
    fingers.add(fingerOf(event));
    touch(fingerOf(event), position(event), true);
  }

  function pointermove(event) {
    if (fingers.has(fingerOf(event))) touch(fingerOf(event), position(event), true, true);
  }

  // Also for a pointer that was taken away, so that no finger stays down.
  function pointerup(event) {
    if (fingers.delete(fingerOf(event))) touch(fingerOf(event), position(event), false);
  }

  // Android scrolls with a finger, so the wheel moves one.
  function onWheel(event) {
    if (fingers.size > 0) return;
    const unit = event.deltaMode === 0 ? 1 : WHEEL_LINE;
    const { width, height } = canvas.value.getBoundingClientRect();
    if (!wheel) {
      wheel = position(event);
      touch(WHEEL_FINGER, wheel, true);
    }
    wheel = {
      x: wheel.x - (event.deltaX * unit) / width,
      y: wheel.y - (event.deltaY * unit) / height,
    };
    const inside = wheel.x > 0 && wheel.x < 1 && wheel.y > 0 && wheel.y < 1;
    if (inside) touch(WHEEL_FINGER, wheel, true, true);
    clearTimeout(wheelTimer);
    // At the edge, the next movement starts again below the pointer.
    if (inside) wheelTimer = setTimeout(liftWheel, WHEEL_PAUSE);
    else liftWheel();
  }

  function liftWheel() {
    clearTimeout(wheelTimer);
    if (wheel) touch(WHEEL_FINGER, wheel, false);
    wheel = null;
  }

  const held = new Set();

  function keydown(event) {
    const { key } = event;
    if (event.isComposing) return;
    if (event.metaKey || event.ctrlKey) {
      const letter = key.toLowerCase();
      if (letter === "v") onPaste();
      else if (EDITING_KEYS.has(letter)) {
        send(
          { type: "key", key: "Control", down: true },
          { type: "key", key: letter, down: true },
          { type: "key", key: letter, down: false },
          { type: "key", key: "Control", down: false },
        );
      } else return; // Such as Command and Q, which belong to the computer.
    } else if (key === "Escape") {
      if (!event.repeat) press("GoBack");
    } else if (NAMED_KEYS.has(key)) {
      // Android repeats a key by itself while it is held.
      if (!held.has(key)) send({ type: "key", key, down: true });
      held.add(key);
    } else if (/^[ -~]$/.test(key)) {
      send({ type: "text", text: key });
    } else return;
    event.preventDefault();
  }

  function keyup({ key }) {
    if (held.delete(key)) send({ type: "key", key, down: false });
  }

  // Another window gets the remaining events, so everything is let go here.
  function blur() {
    held.forEach((key) => send({ type: "key", key, down: false }));
    held.clear();
    liftWheel();
  }
  onUnmounted(blur);

  const listeners = {
    pointerdown,
    pointermove,
    pointerup,
    pointercancel: pointerup,
    wheel: onWheel,
    keydown,
    keyup,
    blur,
  };
  return { listeners, press };
}
