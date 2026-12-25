import { ref } from "vue";

import { freeMemory, recordScreen, rotateDevice, stopRecording, takeScreenshot } from "../services/backend.js";

// The tools of the bars that answer with a sentence.
export function usePhoneTools({ id, screen, attempt, tell }) {
  const rotate = () =>
    attempt(async () => {
      const next = screen.rotation === "portrait" ? "landscape" : "portrait";
      if (!(await rotateDevice(id.value, next))) tell("This app stays upright.");
    });

  const screenshot = () => attempt(async () => tell(`Saved as ${await takeScreenshot(id.value)}`));

  const free = () =>
    attempt(async () => {
      const megabytes = Math.round((await freeMemory(id.value)) / 1024 ** 2);
      tell(megabytes > 0 ? `${megabytes} MB more for apps inside Android.` : "Android has nothing to free now.");
    });

  // When the present recording began, or nothing.
  const recording = ref(null);
  const record = () =>
    attempt(async () => {
      if (recording.value) return stopRecording();
      recording.value = Date.now();
      try {
        tell(`Saved as ${await recordScreen(id.value)}`);
      } finally {
        recording.value = null;
      }
    });

  return { rotate, screenshot, free, record, recording };
}
