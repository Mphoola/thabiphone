<script setup>
import { onMounted, onUnmounted } from "vue";
import { useRoute, useRouter } from "vue-router";

import AppLayout from "./layouts/AppLayout.vue";
import {
  onApplicationsChanged,
  onDevicesChanged,
  onSettingsChanged,
  onShowDevice,
} from "./services/backend.js";
import { useApplicationsStore } from "./stores/applications.js";
import { useDevicesStore } from "./stores/devices.js";
import { usePlatformStore } from "./stores/platform.js";
import { useSettingsStore } from "./stores/settings.js";

const settings = useSettingsStore();
const platform = usePlatformStore();
const devices = useDevicesStore();
const applications = useApplicationsStore();
const route = useRoute();
const router = useRouter();

let stopListening = [];

onMounted(async () => {
  // Listening first, so that no change is missed in between.
  stopListening = await Promise.all([
    onDevicesChanged(devices.load),
    onSettingsChanged(settings.load),
    onApplicationsChanged(applications.reload),
    onShowDevice((id) => router.replace(`/devices/${id}`)),
  ]);
  await Promise.all([settings.load(), platform.load(), devices.load()]);
  await startShownDevice();
});
onUnmounted(() => stopListening.forEach((stop) => stop()));

// Rust adds `?start` when it opens the phone together with ThabiPhone.
async function startShownDevice() {
  const { params, query, path } = route;
  if (query.start === undefined) return;
  const device = devices.overview?.devices.find((item) => item.id === params.id);
  if (device?.status === "stopped") devices.start(device.id);
  // Loading the page again must not start the device again.
  await router.replace(path);
}
</script>

<template>
  <AppLayout />
</template>
