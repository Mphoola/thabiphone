<script setup>
import { computed, onMounted, onUnmounted, ref, watch } from "vue";

import { getLoad } from "../../services/backend.js";
import { describe, pauseAfter } from "../monitoring/reading.js";

const props = defineProps({
  id: { type: String, required: true },
  // Whether Android has started. Measuring would hold it up before.
  ready: { type: Boolean, required: true },
});

const load = ref(null);
let timer;
let left = false;

const values = computed(() => describe(load.value));
const meaning = computed(() => {
  const { ramSize, computerRam } = values.value;
  return ramSize && `Phone: ${ramSize} in use. On this computer: ${computerRam}.`;
});

// Measures only while someone can see it, because measuring takes work too.
async function measure() {
  clearTimeout(timer);
  if (!props.ready) load.value = null;
  if (left || document.hidden || !props.ready) return;
  try {
    load.value = await getLoad(props.id);
  } catch {
    // Android has just ended.
    load.value = null;
  }
  clearTimeout(timer);
  if (!left) timer = setTimeout(measure, pauseAfter(load.value));
}

watch(() => props.ready, measure);
onMounted(() => {
  document.addEventListener("visibilitychange", measure);
  measure();
});
onUnmounted(() => {
  left = true;
  clearTimeout(timer);
  document.removeEventListener("visibilitychange", measure);
});
</script>

<template>
  <dl :title="meaning">
    <div>
      <dt>CPU</dt>
      <dd>{{ values.cpu }}</dd>
    </div>
    <div>
      <dt>RAM</dt>
      <dd>{{ values.ram }}</dd>
    </div>
  </dl>
</template>

<style scoped>
/* The room for the longest values is on the left of both, so nothing around
   them moves or is drawn again when a number changes. */
dl {
  display: flex;
  gap: 14px;
  align-items: center;
  justify-content: end;
  width: 168px;
  height: 28px;
  margin: 0 8px 0 0;
  contain: strict;
  font-variant-numeric: tabular-nums;
  white-space: nowrap;
}

div {
  display: flex;
  gap: 5px;
}

dt {
  color: #a9c6d4;
}

dd {
  margin: 0;
  font-weight: 600;
}
</style>
