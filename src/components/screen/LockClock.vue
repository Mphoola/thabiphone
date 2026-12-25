<script setup>
import { computed } from "vue";

import { useMinute } from "../../composables/useMinute.js";

const now = useMinute();
const day = computed(() => now.value.toLocaleDateString([], { weekday: "long", day: "numeric", month: "long" }));
const time = computed(() => now.value.toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" }));
</script>

<template>
  <div>
    <p>{{ day }}</p>
    <time>{{ time }}</time>
  </div>
</template>

<style scoped>
div {
  text-align: center;
  text-shadow: 0 2px 18px rgb(4 16 36 / 0.45);
}

p {
  margin: 0;
  font-size: clamp(15px, 2.8vh, 22px);
  font-weight: 400;
  letter-spacing: 0.02em;
}

time {
  display: block;
  font-size: clamp(48px, 14vh, 116px);
  font-variant-numeric: tabular-nums;
  font-weight: 200;
  line-height: 1.05;
}
</style>
