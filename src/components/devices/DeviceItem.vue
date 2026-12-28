<script setup>
import { computed, useTemplateRef } from "vue";

import { useDevicesStore } from "../../stores/devices.js";
import ConfirmDialog from "../common/ConfirmDialog.vue";
import { formatBytes } from "../common/format.js";
import { formatCores, formatMegabytes, formatStatus, formatResolution } from "./format.js";

const props = defineProps({ device: { type: Object, required: true } });
defineEmits(["edit"]);

const devices = useDevicesStore();
const deletion = useTemplateRef("deletion");
const force = useTemplateRef("force");

const pending = computed(() => devices.pending[props.device.id]);
const status = computed(() => pending.value ?? props.device.status);
const ended = computed(() => ["stopped", "failed"].includes(status.value));
const show = () => devices.show(props.device.id);
function start() {
  devices.start(props.device.id);
  show();
}
// Rust tells for a stopped device why it cannot start.
const blocked = computed(() => status.value === "stopped" && Boolean(props.device.problem));
const canStop = computed(() => ["starting", "running", "paused"].includes(status.value));
</script>

<template>
  <li class="device">
    <div class="text">
      <h2>{{ device.name }}</h2>
      <p>
        {{ device.android ?? "No Android image" }}<template v-if="device.playStore"> with Play Store</template><template
          v-if="device.abi">, {{ device.abi }}</template>
      </p>
      <p>
        {{ formatMegabytes(device.memoryMb) }} memory, {{ formatCores(device.cpuCores) }},
        {{ formatResolution(device.resolution) }} at {{ device.frameRate }} FPS<template v-if="device.storageBytes">,
          {{ formatBytes(device.storageBytes) }} on disk</template>
      </p>
      <p v-if="ended && device.saved">Saved. Android continues where you left it.</p>
      <p v-if="device.processorDraws">
        This computer's graphics chip is too old for Android, so the processor draws. Android works, but slower.
      </p>
      <p v-if="device.problem" class="problem">{{ device.problem }}</p>
    </div>
    <p class="status" :data-status="status" role="status">{{ formatStatus(status) }}</p>
    <div class="actions" role="group" :aria-label="`Actions for ${device.name}`">
      <template v-if="ended">
        <button class="primary" :disabled="blocked" @click="start">Start</button>
        <button @click="$emit('edit')">Edit</button>
        <button @click="deletion.open()">Delete</button>
      </template>
      <template v-else>
        <button class="primary" @click="show">Open</button>
        <button :disabled="!canStop || Boolean(pending)" @click="devices.stop(device.id)">Stop</button>
        <button
          :disabled="status !== 'running'"
          @click="devices.restart(device.id)"
        >
          Restart
        </button>
        <button v-if="devices.stuck === device.id" class="danger" @click="force.open()">Force stop</button>
      </template>
    </div>
    <ConfirmDialog
      ref="deletion"
      :title="`Delete ${device.name}?`"
      action="Delete"
      danger
      @confirm="devices.remove(device.id)"
    >
      <p>This deletes the apps, files and settings on this device. It cannot be undone.</p>
    </ConfirmDialog>
    <ConfirmDialog
      ref="force"
      :title="`Force ${device.name} to stop?`"
      action="Force stop"
      danger
      @confirm="devices.forceStop(device.id)"
    >
      <p>Android cannot save its data first, so recent changes can be lost.</p>
    </ConfirmDialog>
  </li>
</template>

<style scoped>
.device {
  display: grid;
  grid-template-columns: 1fr 110px auto;
  align-items: center;
  gap: 16px;
  padding: 16px 0;
  border-bottom: 1px solid var(--border);
}

h2 {
  margin: 0;
  font-size: 14px;
  overflow-wrap: anywhere;
}

p {
  margin: 0;
  color: var(--text-muted);
}

.problem {
  color: var(--danger);
}

.status {
  &[data-status="running"] {
    color: var(--accent);
    font-weight: 550;
  }

  &[data-status="failed"] {
    color: var(--danger);
  }
}

.actions {
  display: flex;
  justify-content: flex-end;
  gap: 8px;
  min-width: 190px;
}
</style>
