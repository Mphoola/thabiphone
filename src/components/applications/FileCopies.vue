<script setup>
import { computed, ref } from "vue";

import { sendFiles } from "../../services/backend.js";
import { formatBytes } from "../common/format.js";

// Files on their way into the phone's Download folder, and how it went.
const copying = ref(null);
const result = ref(null);
const problem = ref("");

const summary = computed(() => {
  const names = result.value?.copied ?? [];
  if (names.length === 0) return "";
  if (names.length === 1) return `${names[0]} is in the phone's Download folder.`;
  return `${names.length} files are in the phone's Download folder.`;
});

function close() {
  result.value = null;
  problem.value = "";
}

async function start(id) {
  // Rust refuses a second copy, and the first one keeps its progress.
  const first = copying.value === null;
  close();
  if (first) copying.value = {};
  try {
    result.value = await sendFiles(id, { onProgress: (progress) => (copying.value = progress) });
  } catch (error) {
    problem.value = error.message;
  }
  if (first) copying.value = null;
}

defineExpose({ start });
</script>

<template>
  <div class="copies" :class="{ shown: copying || result || problem }">
    <template v-if="copying">
      <progress aria-label="Copying to the phone" :value="copying.done" :max="copying.total" />
      <p v-if="copying.name">
        Copying {{ copying.name }}: {{ formatBytes(copying.done) }} of {{ formatBytes(copying.total) }}
      </p>
    </template>
    <!-- Always there, so that screen readers announce what appears in them. -->
    <div role="status"><p v-if="summary">{{ summary }}</p></div>
    <div role="alert">
      <p v-if="problem">{{ problem }}</p>
      <p v-for="file in result?.failed" :key="file.name">
        {{ file.name }} was not copied. {{ file.reason }}
      </p>
    </div>
    <button v-if="result || problem" @click="close">Close</button>
  </div>
</template>

<style scoped>
.copies {
  position: fixed;
  right: 12px;
  bottom: 12px;
  left: 12px;
  z-index: 1;
  max-width: 420px;
  margin: 0 auto;

  &.shown {
    padding: 12px 16px;
    border: 1px solid var(--border);
    border-radius: 12px;
    background: var(--raised);
    box-shadow: var(--shadow);
  }
}

progress {
  width: 100%;
}

p {
  margin: 0 0 8px;
  overflow-wrap: anywhere;
}
</style>
