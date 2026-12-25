<script setup>
import { computed, ref, useTemplateRef, watch } from "vue";

import ApplicationItem from "../components/applications/ApplicationItem.vue";
import InstallationHistory from "../components/applications/InstallationHistory.vue";
import InstallDialog from "../components/applications/InstallDialog.vue";
import InstallProgress from "../components/applications/InstallProgress.vue";
import EmptyState from "../components/common/EmptyState.vue";
import ErrorNotice from "../components/common/ErrorNotice.vue";
import { useApplicationsStore } from "../stores/applications.js";
import { useDevicesStore } from "../stores/devices.js";

const devices = useDevicesStore();
const applications = useApplicationsStore();
const dialog = useTemplateRef("dialog");

const id = computed(() => devices.running?.id);
// The system's own file dialog is open.
const choosing = ref(false);

watch(id, (device) => device && applications.load(device), { immediate: true });

async function choose() {
  choosing.value = true;
  const file = await applications.choose(id.value);
  choosing.value = false;
  if (file) dialog.value?.open(file);
}

async function open(app) {
  const device = id.value;
  if (await applications.open(device, app)) devices.show(device);
}
</script>

<template>
  <header>
    <h1>Applications</h1>
    <button
      v-if="id && applications.list"
      class="primary"
      :disabled="choosing || applications.installing !== null"
      @click="choose"
    >
      Install app
    </button>
  </header>

  <template v-if="id">
    <ErrorNotice v-if="applications.error" title="Application problem" :error="applications.error" />
    <InstallProgress
      :installing="applications.installing"
      :installed="applications.installed"
      @open="open"
    />
    <template v-if="applications.list">
      <ul v-if="applications.list.length > 0" class="card" :aria-label="`Apps on ${devices.running.name}`">
        <ApplicationItem
          v-for="app in applications.list"
          :key="app.package"
          :app="app"
          :removing="applications.removing.includes(app.package)"
          @open="open(app)"
          @uninstall="applications.uninstall(id, app)"
        />
      </ul>
      <EmptyState v-else title="No apps installed">
        Install an app file (APK, XAPK, APKS or APKM) on {{ devices.running.name }}. Android's own apps are not listed here.
      </EmptyState>
      <InstallationHistory :events="applications.history" />
      <InstallDialog
        ref="dialog"
        :installed="applications.list"
        @install="(file) => applications.install(id, file)"
      />
    </template>
    <p v-else-if="!applications.error" role="status">Reading the apps on {{ devices.running.name }}</p>
  </template>
  <EmptyState v-else-if="devices.overview" title="No running device">
    Apps live on an Android device. Start one under <RouterLink to="/devices">Devices</RouterLink>
    and wait until Android has started.
  </EmptyState>
</template>

<style scoped>
header {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
}

p {
  color: var(--text-muted);
}
</style>
