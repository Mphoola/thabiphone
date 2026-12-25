<script setup>
import { computed, ref, watch } from "vue";

import * as backend from "../../services/backend.js";
import { useDevicesStore } from "../../stores/devices.js";
import ErrorNotice from "../common/ErrorNotice.vue";
import PortList from "./PortList.vue";

const INTERNET = {
  works: "Works",
  unreachable: "Android has a network, but cannot reach the internet",
  noNetwork: "Android has no network",
};

const devices = useDevicesStore();
const id = computed(() => devices.running?.id);
const connection = ref(null);
const error = ref(null);
const checking = ref(false);

async function check() {
  const device = id.value;
  checking.value = true;
  try {
    const answer = await backend.getConnection(device);
    if (device === id.value) connection.value = answer;
    error.value = null;
  } catch (caught) {
    error.value = caught;
  } finally {
    checking.value = false;
  }
}

watch(
  id,
  (device) => {
    connection.value = null;
    error.value = null;
    if (device) check();
  },
  { immediate: true },
);
</script>

<template>
  <p v-if="!id">Start a device to see its connection.</p>
  <template v-else>
    <ErrorNotice v-if="error" title="Connection problem" :error="error" />
    <p v-if="!connection && checking" role="status">Checking {{ devices.running.name }}</p>
    <template v-if="connection">
      <dl>
        <dt>Internet</dt>
        <dd role="status">{{ checking ? "Checking" : INTERNET[connection.internet] }}</dd>
        <dt>adb name</dt>
        <dd>{{ connection.serial }}</dd>
        <dt>adb version</dt>
        <dd>{{ connection.adbVersion }}</dd>
        <dt>adb program</dt>
        <dd>{{ connection.adb }}</dd>
      </dl>
      <button :disabled="checking" @click="check">Check again</button>
      <PortList :device-id="id" :ports="connection.ports" @changed="(ports) => (connection.ports = ports)" />
    </template>
  </template>
</template>

<style scoped>
p {
  margin: 0;
  color: var(--text-muted);
}

dl {
  display: grid;
  grid-template-columns: 140px 1fr;
  gap: 6px 16px;
  margin: 0 0 12px;
}

dt {
  color: var(--text-muted);
}

dd {
  margin: 0;
  overflow-wrap: anywhere;
  user-select: text;
}
</style>
