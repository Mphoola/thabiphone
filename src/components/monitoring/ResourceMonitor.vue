<script setup>
import { computed, onMounted, onUnmounted, ref } from "vue";

import { getUsage } from "../../services/backend.js";
import { formatBytes } from "../common/format.js";
import { describe, pauseAfter } from "./reading.js";

const props = defineProps({
  device: { type: Object, required: true },
});

const usage = ref(null);
const error = ref(null);
let timer;
let left = false;

const groups = computed(() => {
  const values = describe(usage.value);
  return [
    {
      title: `${props.device.name} uses now`,
      rows: [
        ["CPU", values.cpu],
        ["RAM", values.ram, values.ramSize],
      ],
    },
    {
      title: "On this computer",
      rows: [
        ["CPU", values.computerCpu, `100% is one of ${values.computerCores} cores`],
        ["RAM", values.computerRam, "Android, the engine and this app"],
        ["Storage", formatBytes(usage.value.storageBytes)],
      ],
    },
  ];
});

// Measures only while someone can see it, because measuring takes work too.
async function measure() {
  clearTimeout(timer);
  if (left || document.hidden) return;
  try {
    usage.value = await getUsage(props.device.id);
    error.value = null;
  } catch (caught) {
    error.value = caught;
  }
  clearTimeout(timer);
  if (!left) timer = setTimeout(measure, pauseAfter(usage.value));
}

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
  <section :aria-label="`Resources of ${device.name}`">
    <p v-if="error" role="alert">{{ error.message }}</p>
    <template v-for="group in groups" v-else-if="usage" :key="group.title">
      <h2>{{ group.title }}</h2>
      <dl>
        <div v-for="[name, value, note] in group.rows" :key="name">
          <dt>{{ name }}<small v-if="note">{{ note }}</small></dt>
          <dd>{{ value }}</dd>
        </div>
      </dl>
    </template>
    <p v-else>Measuring</p>
  </section>
</template>

<style scoped>
section {
  margin-top: 28px;
}

h2 {
  margin: 0 0 6px;
  font-size: 14px;
}

p {
  margin: 0;
  color: var(--text-muted);
}

dl {
  margin: 0 0 20px;
}

dl > div {
  display: flex;
  justify-content: space-between;
  gap: 24px;
  padding: 7px 0;

  & + div {
    border-top: 1px solid var(--border);
  }
}

dt {
  color: var(--text-muted);
}

small {
  margin-left: 8px;
  font-size: 12px;
}

dd {
  margin: 0;
  font-variant-numeric: tabular-nums;
}
</style>
