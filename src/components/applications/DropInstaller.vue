<script setup>
import { nextTick, onMounted, onUnmounted, ref, useTemplateRef } from "vue";

import { onDragging, onDropped } from "../../services/backend.js";
import { useApplicationsStore } from "../../stores/applications.js";
import { useDevicesStore } from "../../stores/devices.js";
import FileCopies from "./FileCopies.vue";
import InstallDialog from "./InstallDialog.vue";

// What is dropped anywhere on the window. For an app, the person still sees what
// it is, and agrees, before it is installed. Other files are copied at once.
const emit = defineEmits(["install"]);

const devices = useDevicesStore();
const applications = useApplicationsStore();
const dialog = useTemplateRef("dialog");
const notice = useTemplateRef("notice");
const copies = useTemplateRef("copies");

const dragging = ref(false);
// Why the dropped file cannot be installed.
const problem = ref("");
let stopListening = [];

async function explain(text) {
  problem.value = text;
  await nextTick();
  if (!notice.value.open) notice.value.showModal();
}

async function dropped({ file, files, error }) {
  if (error) return explain(error.message);
  const id = devices.running?.id;
  if (!id) return explain("Android must be running first. Start a device, then drop the file again.");
  if (files) return copies.value.start(id);
  // The list tells whether this replaces an app.
  await applications.load(id);
  dialog.value?.open(file);
}

function install(file) {
  const id = devices.running?.id;
  if (!id) return explain("Android is no longer running. Start a device, then drop the file again.");
  applications.install(id, file);
  emit("install");
}

onMounted(async () => {
  stopListening = await Promise.all([onDragging((now) => (dragging.value = now)), onDropped(dropped)]);
});
onUnmounted(() => stopListening.forEach((stop) => stop()));
</script>

<template>
  <div v-if="dragging" class="target"><p>Drop an app to install it, or other files to copy them to the phone</p></div>
  <InstallDialog ref="dialog" :installed="applications.list ?? []" @install="install" />
  <FileCopies ref="copies" />
  <dialog ref="notice" aria-labelledby="drop-title">
    <h1 id="drop-title">This cannot be used</h1>
    <p role="alert">{{ problem }}</p>
    <form method="dialog" class="buttons"><button autofocus>Close</button></form>
  </dialog>
</template>

<style scoped>
.target {
  position: fixed;
  inset: 0;
  z-index: 1;
  display: grid;
  place-items: center;
  border: 3px solid var(--accent);
  background: color-mix(in srgb, var(--surface) 80%, transparent);
  padding: 24px;
  font-weight: 650;
  text-align: center;
  pointer-events: none;
}

dialog {
  width: min(400px, 90vw);
}

h1 {
  margin: 0 0 8px;
  font-size: 15px;
}
</style>
