<script setup>
import { formatBytes } from "../common/format.js";

defineProps({
  // The app that is being installed, if any.
  installing: { type: Object, default: null },
  // The app that was installed last, if any.
  installed: { type: Object, default: null },
});
defineEmits(["open"]);
</script>

<template>
  <!-- One element around it all, so that a page can give it a place. -->
  <div>
    <div v-if="installing" class="notice">
      <!-- Without a value the bar shows activity instead of an amount. -->
      <progress
        :aria-label="`Installation of ${installing.name}`"
        :value="installing.step === 'copying' ? installing.done : undefined"
        :max="installing.step === 'copying' ? installing.total : undefined"
      />
      <span v-if="installing.step === 'copying'">
        Copying {{ installing.name }}: {{ formatBytes(installing.done) }} of
        {{ formatBytes(installing.total) }}
      </span>
      <span v-else>Installing {{ installing.name }}</span>
    </div>
    <!-- Always there, so that screen readers announce what appears in it. -->
    <div role="status">
      <div v-if="installed && !installing" class="notice">
        <span class="done">{{ installed.name }} is installed.</span>
        <button class="primary" @click="$emit('open', installed)">Open {{ installed.name }}</button>
      </div>
    </div>
  </div>
</template>

<style scoped>
.notice {
  display: flex;
  align-items: center;
  gap: 14px;
  margin-bottom: 20px;
  padding: 12px 16px;
  border: 1px solid var(--border);
  border-radius: 12px;
  background: var(--raised);
  box-shadow: var(--shadow);
}

progress,
.done {
  flex: 1;
}
</style>
