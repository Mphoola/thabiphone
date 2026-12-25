import { onMounted, onUnmounted, reactive, ref, shallowRef, watch, watchEffect } from "vue";

import { closeScreen, drawScreen, nextFrame, openScreen, placeScreen } from "../services/backend.js";

const RESIZE_PAUSE = 150;
const RETRY_PAUSE = 1000;
const DARK_PAUSE = 1000;
// An app can be as plain as that by itself.
const LONGEST_WAIT = 4000;
const PIXEL_STEP = 97;
const BLACK = new Uint32Array(new Uint8Array([0, 0, 0, 255]).buffer)[0];
// Android's shape is rounded, so it can miss that of the box by a little.
const NEARLY = 1.015;

// A desktop is wide without being turned.
export const isTurned = (rotation) => rotation === "landscape" || rotation === "reverseLandscape";
const pause = (time) => new Promise((resolve) => setTimeout(resolve, time));

// The same as `Look` in Rust.
function lookOf({ pixels, rotation }) {
  const colours = new Uint32Array(pixels.buffer, 0, pixels.length / 4);
  let sample = 0;
  let same = 0;
  for (let index = 0; index < colours.length; index += PIXEL_STEP) {
    sample += 1;
    if (colours[index] === colours[0]) same += 1;
  }
  return { rotation, plain: same >= sample * 0.98, black: colours.every((colour) => colour === BLACK) };
}

// Shows a running device as large as its box allows. `running` tells whether
// there is a screen to show. The picture lies behind the see-through canvas
// where the system can do that, and is drawn on the canvas otherwise.
export function useFrames({ canvas, box, device, running }) {
  // A device that runs already has drawn its first picture. The engine does not
  // tell when Android's screen turns off. The last picture is black then, so
  // `dark` means that a black picture stands still. A black app looks the same.
  const screen = reactive({ rotation: "portrait", dark: false, pictured: running.value });
  const error = shallowRef(null);
  // Whether the picture lies behind the page.
  const behind = ref(true);
  // Changes with everything that needs a new stream, and ends the old loop.
  let turn = 0;
  let stream = null;
  let observer;
  let timer;
  let darkTimer;
  let longestTimer;
  let fresh = false;

  // Asks for no more pixels than the window shows, and never for more than
  // the device has.
  function fit() {
    const [upright, high] = device.value.size;
    const [width, height] = isTurned(screen.rotation) ? [high, upright] : [upright, high];
    const { clientWidth, clientHeight } = box.value;
    const scale = Math.min(clientWidth / width, clientHeight / height);
    const nearly = Math.max(clientWidth / width, clientHeight / height) < scale * NEARLY;
    const shown = nearly
      ? { width: clientWidth, height: clientHeight }
      : { width: Math.floor(width * scale), height: Math.floor(height * scale) };
    canvas.value.style.width = `${shown.width}px`;
    canvas.value.style.height = `${shown.height}px`;
    if (behind.value) place(shown);
    const detail = Math.min(1, scale * devicePixelRatio);
    return { width: Math.round(width * detail), height: Math.round(height * detail) };
  }

  // The picture has the same place as the canvas, in the middle of the box.
  async function place(shown) {
    const { left, top } = box.value.getBoundingClientRect();
    const x = left + (box.value.clientWidth - shown.width) / 2;
    const y = top + (box.value.clientHeight - shown.height) / 2;
    try {
      await placeScreen({ x, y, ...shown });
    } catch {
      drawHere();
    }
  }

  function drawHere() {
    behind.value = false;
    placeScreen(null).catch(() => {});
  }

  function draw({ pixels, width, height }) {
    const { value: target } = canvas;
    if (target.width !== width || target.height !== height) {
      target.width = width;
      target.height = height;
    }
    target.getContext("2d", { alpha: false }).putImageData(new ImageData(pixels, width, height), 0, 0);
  }

  function watchForDark(black) {
    clearTimeout(darkTimer);
    screen.dark = false;
    if (black) darkTimer = setTimeout(() => (screen.dark = true), DARK_PAUSE);
  }

  function end() {
    turn += 1;
    clearTimeout(darkTimer);
    if (stream !== null) closeScreen(stream);
    stream = null;
  }

  async function show() {
    end();
    if (!running.value || document.hidden || box.value.clientHeight === 0) return;
    const mine = turn;
    while (mine === turn) {
      try {
        const opened = await openScreen(device.value.id, fit());
        if (mine !== turn) {
          closeScreen(opened);
          return;
        }
        stream = opened;
        error.value = null;
        await follow(mine, opened);
      } catch (caught) {
        if (mine === turn) error.value = caught;
      }
      // The device can have ended without the status being here yet.
      if (mine === turn) await pause(RETRY_PAUSE);
    }
  }

  // Tells how the next picture looks once it is drawn, and null at the end.
  async function drawNext(opened, last) {
    if (behind.value) {
      try {
        return await drawScreen(opened, last);
      } catch {
        drawHere();
      }
    }
    const frame = await nextFrame(opened);
    if (!frame || frame.width === 0) return frame && {};
    draw(frame);
    return lookOf(frame);
  }

  // Asks for the next frame only after drawing the last one, so frames never
  // pile up.
  async function follow(mine, opened) {
    let look = null;
    for (;;) {
      look = await drawNext(opened, look);
      if (mine !== turn || !look) return;
      if (!look.rotation) continue;
      watchForDark(look.black);
      // Android says it has booted before it has drawn the home screen.
      if (!look.plain) screen.pictured = true;
      if (screen.rotation !== look.rotation) {
        screen.rotation = look.rotation;
        show();
        return;
      }
    }
  }

  // Android has started again meanwhile, so its first picture is still to come.
  function renew() {
    screen.pictured = false;
    clearTimeout(longestTimer);
    longestTimer = setTimeout(() => (screen.pictured = running.value), LONGEST_WAIT);
    show();
  }

  function resized() {
    clearTimeout(timer);
    if (running.value) fit();
    timer = setTimeout(show, RESIZE_PAUSE);
  }

  onMounted(() => {
    observer = new ResizeObserver(resized);
    observer.observe(box.value);
    document.addEventListener("visibilitychange", show);
  });
  onUnmounted(() => {
    observer.disconnect();
    clearTimeout(timer);
    clearTimeout(longestTimer);
    document.removeEventListener("visibilitychange", show);
    end();
    if (behind.value) placeScreen(null).catch(() => {});
    document.documentElement.classList.remove("see-through");
  });
  watch(
    () => device.value?.status,
    (status) => {
      if (status !== "running") fresh = status === "starting";
    },
    { immediate: true, flush: "sync" },
  );
  watch(
    running,
    (now) => {
      clearTimeout(longestTimer);
      if (now && fresh) longestTimer = setTimeout(() => (screen.pictured = running.value), LONGEST_WAIT);
      if (!now) screen.pictured = false;
      show();
    },
    { flush: "post" },
  );

  // A desktop has taken another shape.
  watch(
    () => running.value && device.value?.size.join(),
    (now, before) => now && before && show(),
  );

  // See `base.css`. Only with a picture behind it may the page be see-through.
  watchEffect(() => {
    const seeThrough = behind.value && running.value && screen.pictured;
    document.documentElement.classList.toggle("see-through", seeThrough);
  });

  return { screen, error, renew };
}
