import { shallowReactive } from "vue";

import { closeScreen, nextFrame, openScreen } from "../services/backend.js";

// As much as a card of the recent apps needs.
const SCALE = 0.5;

const overlap = (one, other) =>
  one[0] < other[2] && other[0] < one[2] && one[1] < other[3] && other[1] < one[3];

// Android's screen now, and how much smaller the picture is.
export async function photographScreen(id, [width, height]) {
  const stream = await openScreen(id, {
    width: Math.round(width * SCALE),
    height: Math.round(height * SCALE),
  });
  let frame;
  try {
    frame = await nextFrame(stream);
  } finally {
    closeScreen(stream);
  }
  if (!frame || frame.width === 0) return null;
  return { image: new ImageData(frame.pixels, frame.width, frame.height), scale: frame.width / width };
}

// The last look of each window, by its number. Android's screen is photographed
// only when the person leaves a window or asks for the recent apps. A window
// that is covered keeps its picture from before.
export function useWindowPictures(id) {
  const pictures = shallowReactive(new Map());

  async function photograph(windows, size) {
    const open = new Set(windows.map(({ task }) => task));
    [...pictures.keys()].filter((task) => !open.has(task)).forEach((task) => pictures.delete(task));
    const visible = windows.filter((window) => window.visible);
    const clear = visible.filter(
      (window, index) => !visible.slice(0, index).some((above) => overlap(above.bounds, window.bounds)),
    );
    if (clear.length === 0) return;
    const picture = await photographScreen(id.value, size);
    if (!picture) return;
    const { image, scale } = picture;
    for (const { task, bounds } of clear) {
      const [left, top, right, bottom] = bounds.map((edge) => Math.round(edge * scale));
      const canvas = document.createElement("canvas");
      canvas.width = right - left;
      canvas.height = bottom - top;
      canvas.getContext("2d").putImageData(image, -left, -top);
      pictures.set(task, canvas.toDataURL("image/jpeg", 0.8));
    }
  }

  return { pictures, photograph };
}
