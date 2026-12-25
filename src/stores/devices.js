import { defineStore } from "pinia";
import { computed, ref } from "vue";

import * as backend from "../services/backend.js";

export const useDevicesStore = defineStore("devices", () => {
  // Null until Rust has answered.
  const overview = ref(null);
  const error = ref(null);
  // What Rust is still doing, by device id: "starting", "stopping",
  // "restarting" or "deleting".
  const pending = ref({});
  // The device that did not shut down when asked, if any.
  const stuck = ref(null);

  // Only one device runs at a time. Its apps can be managed once it has booted.
  const running = computed(() =>
    overview.value?.devices.find((item) => item.status === "running" && !pending.value[item.id]),
  );

  async function request(call) {
    overview.value = await call();
    error.value = null;
  }

  async function load() {
    try {
      overview.value = await backend.getDevices();
    } catch (caught) {
      error.value = caught;
    }
  }

  async function run(id, action, call) {
    pending.value[id] = action;
    stuck.value = null;
    try {
      await request(call);
    } catch (caught) {
      error.value = caught;
      // Shows the state the device is really in.
      await load();
      const device = overview.value?.devices.find((item) => item.id === id);
      const running = device && !["stopped", "failed"].includes(device.status);
      if (["stopping", "restarting"].includes(action) && running) stuck.value = id;
    } finally {
      delete pending.value[id];
    }
  }

  // The form shows these two failures itself.
  const create = (device) => request(() => backend.createDevice(device));
  const update = (id, settings) => request(() => backend.updateDevice(id, settings));

  const remove = (id) => run(id, "deleting", () => backend.deleteDevice(id));
  // Android has a window of its own.
  async function show(id) {
    try {
      await backend.showPhone(id);
    } catch (caught) {
      error.value = caught;
    }
  }

  const start = (id) => run(id, "starting", () => backend.startDevice(id));
  const stop = (id) => run(id, "stopping", () => backend.stopDevice(id));
  const forceStop = (id) => run(id, "stopping", () => backend.stopDevice(id, { force: true }));
  const restart = (id) => run(id, "restarting", () => backend.restartDevice(id));

  return {
    overview,
    error,
    pending,
    stuck,
    running,
    load,
    create,
    update,
    remove,
    show,
    start,
    stop,
    forceStop,
    restart,
  };
});
