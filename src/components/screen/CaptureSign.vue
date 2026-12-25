<script setup>
import { computed } from "vue";

import AppIcon from "../common/AppIcon.vue";

const props = defineProps({
  // The running device, or null.
  device: { type: Object, default: null },
});

const allowed = computed(() => ["camera", "microphone"].filter((name) => props.device?.[name]));
// Only macOS knows whether an app uses it at this moment, and shows that itself.
const label = computed(() => `Android can use the ${allowed.value.join(" and the ")}`);
</script>

<template>
  <span v-if="allowed.length > 0" class="capture" role="img" :aria-label="label" :title="label">
    <AppIcon v-for="name in allowed" :key="name" :name="name" />
  </span>
</template>

<style scoped>
.capture {
  display: flex;
  flex-wrap: wrap;
  gap: 4px;
  align-items: center;
  justify-content: center;
  padding: 0 6px;
  opacity: 0.75;
}
</style>
