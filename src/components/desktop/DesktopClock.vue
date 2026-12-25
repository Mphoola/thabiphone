<script setup>
import { computed } from "vue";

import { useMinute } from "../../composables/useMinute.js";

const now = useMinute();
const time = computed(() => now.value.toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" }));
</script>

<template>
  <time>{{ time }}</time>
</template>

<style scoped>
time {
  padding: 0 4px;
  font-weight: 600;
  font-variant-numeric: tabular-nums;
}
</style>
