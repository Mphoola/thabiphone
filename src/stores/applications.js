import { defineStore } from "pinia";
import { ref } from "vue";

import * as backend from "../services/backend.js";

export const useApplicationsStore = defineStore("applications", () => {
  // The device that `list` belongs to. Null until Rust has answered.
  const deviceId = ref(null);
  const list = ref(null);
  // What was installed and removed on the device, newest first.
  const history = ref([]);
  const error = ref(null);
  // The app that is being installed: { name, step, done, total }.
  const installing = ref(null);
  // The app that was installed last on this device.
  const installed = ref(null);
  // Package names of apps that are being removed.
  const removing = ref([]);

  function use(id) {
    if (deviceId.value === id) return;
    deviceId.value = id;
    list.value = null;
    history.value = [];
    error.value = null;
    installed.value = null;
  }

  // An answer that arrives after the device has changed is of no use.
  async function attempt(id, action) {
    try {
      const result = await action();
      if (deviceId.value !== id) return null;
      error.value = null;
      return result;
    } catch (caught) {
      if (deviceId.value === id) error.value = caught;
      return null;
    }
  }

  async function load(id) {
    use(id);
    const apps = await attempt(id, () => backend.getApplications(id));
    if (!apps) return;
    list.value = apps;
    await loadHistory(id);
  }

  async function loadHistory(id) {
    const events = await attempt(id, () => backend.getHistory(id));
    if (events) history.value = events;
  }

  const reload = () => (deviceId.value ? load(deviceId.value) : undefined);

  // Null when no file was chosen, or when it cannot be installed.
  const choose = (id) => attempt(id, backend.chooseApk);

  async function install(id, app) {
    installed.value = null;
    installing.value = { name: app.name, step: "starting" };
    const onProgress = (progress) => {
      if (installing.value) installing.value = { name: app.name, ...progress };
    };
    const result = await attempt(id, () => backend.installApk(id, { onProgress }));
    installing.value = null;
    if (!result) return;
    installed.value = result;
    await load(id);
  }

  const open = (id, app) =>
    attempt(id, async () => {
      await backend.openApplication(id, app.package);
      return true;
    });

  async function uninstall(id, app) {
    removing.value.push(app.package);
    const apps = await attempt(id, () => backend.uninstallApplication(id, app.package));
    removing.value = removing.value.filter((name) => name !== app.package);
    if (!apps) return;
    list.value = apps;
    if (installed.value?.package === app.package) installed.value = null;
    await loadHistory(id);
  }

  return {
    list,
    history,
    error,
    installing,
    installed,
    removing,
    load,
    reload,
    choose,
    install,
    open,
    uninstall,
  };
});
