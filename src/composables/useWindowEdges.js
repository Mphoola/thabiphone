import { onMounted, onUnmounted, ref } from "vue";

// How far the pointer may be from an edge, on both sides, in pixels of the page.
const REACH = 8;
// The smallest window, and Android's title bar with its buttons from the right
// edge, in Android's pixels. A desktop always has 200 of them for an inch.
const SMALLEST = [320, 275];
export const BAR = 53;
const BUTTONS = 170;
const MAXIMIZE = [54, 108];
export const BACK = 60;

// Where a pointer is, in Android's pixels.
export function placeOf({ target, clientX, clientY }, size) {
  const { left, top, width } = target.getBoundingClientRect();
  const scale = size[0] / width;
  return { x: (clientX - left) * scale, y: (clientY - top) * scale, scale, left, top };
}

const SHAPES = { left: "ew", right: "ew", top: "ns", bottom: "ns" };

// What of the windows lies at a point: the edges that a drag there moves, the
// button for the whole screen, or the empty part of the title bar.
export function findPart(windows, x, y, reach) {
  for (const window of windows) {
    if (!window.visible) continue;
    const [left, top, right, bottom] = window.bounds;
    const outside = window.maximized ? 0 : reach;
    if (x < left - outside || x > right + outside || y < top - outside || y > bottom + outside) continue;
    // Nothing lies above an app without a title bar.
    if (!window.framed) return null;
    const edges = [];
    if (!window.maximized) {
      const near = (distance, wide) => Math.abs(distance) <= (wide ? reach * 2 : reach);
      const beside = near(x - left) || near(x - right);
      const over = near(y - top) || near(y - bottom);
      if (near(y - top, beside)) edges.push("top");
      else if (near(y - bottom, beside)) edges.push("bottom");
      if (near(x - left, over)) edges.push("left");
      else if (near(x - right, over)) edges.push("right");
    }
    if (edges.length > 0) return { window, edges };
    if (y > top + BAR) return null;
    const fromRight = right - x;
    if (fromRight > MAXIMIZE[0] && fromRight < MAXIMIZE[1]) return { window, button: true };
    return fromRight > BUTTONS && x > left + BACK ? { window, title: true } : null;
  }
  return null;
}

// The new bounds after a drag. A window never gets smaller than useful.
export function moveEdges(bounds, edges, dx, dy, [width, height]) {
  let [left, top, right, bottom] = bounds;
  const within = (value, low, high) => Math.round(Math.max(low, Math.min(high, value)));
  if (edges.includes("left")) left = within(left + dx, 0, right - SMALLEST[0]);
  if (edges.includes("right")) right = within(right + dx, left + SMALLEST[0], width);
  if (edges.includes("top")) top = within(top + dy, 0, bottom - SMALLEST[1]);
  if (edges.includes("bottom")) bottom = within(bottom + dy, top + SMALLEST[1], height);
  return [left, top, right, bottom];
}

function shapeOf(part) {
  if (!part?.edges) return "";
  const [one, other] = part.edges;
  if (!other) return `${SHAPES[one]}-resize`;
  return (one === "top") === (other === "left") ? "nwse-resize" : "nesw-resize";
}

// Android gives a window handles at its corners only, because ThabiPhone's mouse
// is a finger there. Here every edge has one. The events are taken before the
// canvas gets them, and everything else goes to Android.
export function useWindowEdges({ windows, stale, size, onResize, onToggle }) {
  // The new place of a window while it is dragged, in pixels of the page.
  const outline = ref(null);
  let drag = null;
  let pressed = null;

  const isScreen = (target) => target instanceof HTMLCanvasElement;
  function partAt(event) {
    if (stale.value) return null;
    const { x, y, scale } = placeOf(event, size.value);
    return findPart(windows.value, x, y, REACH * scale);
  }
  function take(event) {
    event.preventDefault();
    event.stopPropagation();
  }

  function down(event) {
    if (!isScreen(event.target) || event.button !== 0 || event.ctrlKey) return;
    const part = partAt(event);
    if (part?.button) pressed = part.window;
    else if (part?.edges) {
      drag = { ...part, pointer: event.pointerId, start: placeOf(event, size.value), bounds: part.window.bounds };
      event.target.setPointerCapture(event.pointerId);
    } else return;
    event.target.focus();
    take(event);
  }

  function move(event) {
    if (!isScreen(event.target)) return;
    if (!drag) {
      if (event.buttons === 0) event.target.style.cursor = shapeOf(partAt(event));
      return;
    }
    take(event);
    if (event.pointerId !== drag.pointer) return;
    const { start, edges, window } = drag;
    const { x, y, scale, left, top } = placeOf(event, size.value);
    drag.bounds = moveEdges(window.bounds, edges, x - start.x, y - start.y, size.value);
    const [from, over, to, under] = drag.bounds.map((edge) => edge / scale);
    outline.value = {
      left: `${left + from}px`,
      top: `${top + over}px`,
      width: `${to - from}px`,
      height: `${under - over}px`,
    };
  }

  function up(event) {
    if (drag && event.pointerId === drag.pointer) {
      take(event);
      const { window, bounds } = drag;
      stop();
      if (event.type === "pointerup" && bounds.some((edge, index) => edge !== window.bounds[index])) {
        onResize(window, bounds);
      }
    } else if (pressed) {
      take(event);
      const window = pressed;
      pressed = null;
      if (isScreen(event.target) && partAt(event)?.button) onToggle(window);
    }
  }

  function twice(event) {
    const part = isScreen(event.target) && partAt(event);
    if (part?.title) onToggle(part.window);
  }

  function stop() {
    drag = null;
    outline.value = null;
  }
  function keydown(event) {
    if (!drag || event.key !== "Escape") return;
    event.stopImmediatePropagation();
    event.preventDefault();
    stop();
  }

  const listeners = { pointerdown: down, pointermove: move, pointerup: up, pointercancel: up, dblclick: twice };
  onMounted(() => {
    Object.entries(listeners).forEach(([name, listener]) => document.addEventListener(name, listener, true));
    window.addEventListener("keydown", keydown, true);
  });
  onUnmounted(() => {
    Object.entries(listeners).forEach(([name, listener]) => document.removeEventListener(name, listener, true));
    window.removeEventListener("keydown", keydown, true);
  });

  return { outline };
}
