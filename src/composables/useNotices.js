import { onUnmounted, ref, watch } from "vue";

import { onSharedProblem } from "../services/backend.js";
import { useApplicationsStore } from "../stores/applications.js";

const MESSAGE_TIME = 6000;
const INSTALLED_TIME = 8000;

// What is said for a while. It covers a part of Android, so it does not stay.
export function useNotices() {
  const applications = useApplicationsStore();
  const message = ref("");
  let messageTimer;
  let installedTimer;

  function tell(text) {
    clearTimeout(messageTimer);
    message.value = text;
    messageTimer = setTimeout(() => (message.value = ""), MESSAGE_TIME);
  }

  const listening = onSharedProblem(tell);

  watch(
    () => applications.installed,
    (app) => {
      clearTimeout(installedTimer);
      if (app) installedTimer = setTimeout(() => (applications.installed = null), INSTALLED_TIME);
    },
  );
  onUnmounted(() => {
    listening.then((stop) => stop());
    clearTimeout(messageTimer);
    clearTimeout(installedTimer);
  });

  return { message, tell };
}
