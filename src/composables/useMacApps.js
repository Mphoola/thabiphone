import { onMounted, ref } from "vue";

import { addToMac, getMacApps, removeFromMac } from "../services/backend.js";

// Android apps that also have a launcher among the Mac's own apps.
export function useMacApps({ attempt, tell }) {
  // Their packages, or null where the system cannot have any.
  const added = ref(null);

  async function load() {
    try {
      added.value = await getMacApps();
    } catch (error) {
      console.warn("The launchers are not known", error);
    }
  }
  onMounted(load);

  const add = (app) =>
    attempt(async () => {
      added.value = await addToMac(app);
      tell(`${app.name} is now in Applications > ThabiPhone Apps. Drag it to your Mac's Dock if you like.`);
    });
  const remove = (app) =>
    attempt(async () => {
      added.value = await removeFromMac(app);
      tell(`${app.name} was removed from your Mac's apps. It stays in Android.`);
    });

  function actionsOf(app) {
    if (!added.value) return [];
    return added.value.includes(app.package)
      ? [{ label: "Remove from Mac", run: () => remove(app) }]
      : [{ label: "Add to Mac", run: () => add(app) }];
  }

  return { load, actionsOf };
}
