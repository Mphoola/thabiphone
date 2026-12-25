<script setup>
import { computed } from "vue";

import { formatBytes } from "../common/format.js";

const props = defineProps({
  name: { type: String, required: true },
  // From the images store: { stage, receivedBytes, totalBytes }
  download: { type: Object, required: true },
});

const transferring = computed(() => props.download.stage === "downloading");

const status = computed(() => {
  switch (props.download.stage) {
    case "starting":
      return "Connecting";
    case "downloading":
      return `${formatBytes(props.download.receivedBytes)} of ${formatBytes(props.download.totalBytes)}`;
    case "verifying":
      return "Checking the file";
    case "unpacking":
      return "Installing";
    default:
      return null;
  }
});
</script>

<template>
  <div class="progress">
    <!-- Without a value the bar shows activity instead of an amount. -->
    <progress
      :aria-label="`Download of ${name}`"
      :value="transferring ? download.receivedBytes : undefined"
      :max="transferring ? download.totalBytes : undefined"
    />
    <span>{{ status }}</span>
  </div>
</template>

<style scoped>
.progress {
  display: flex;
  align-items: center;
  gap: 14px;
  margin-top: 8px;
}

progress {
  flex: 1;
  min-width: 0;
}
</style>
