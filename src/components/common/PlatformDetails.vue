<script setup>
import { computed } from "vue";

import { usePlatformStore } from "../../stores/platform.js";
import ErrorNotice from "./ErrorNotice.vue";

const platform = usePlatformStore();

const HYPERVISOR = new Map([
  [true, "available"],
  [false, "not available"],
  [null, "unknown"],
]);

const ENGINE = {
  notInstalled: () => "Not installed",
  ready: (engine) => `${engine.name} ${engine.version}, ${engine.acceleration}`,
  noAcceleration: (engine) => `${engine.name} ${engine.version}, no hardware acceleration`,
};

const rows = computed(() => {
  const { info, engine } = platform;
  const result = [];
  if (info) {
    result.push(
      ["System", `${info.osName} ${info.osVersion}`],
      ["Chip", info.chip],
      ["Architecture", info.architecture],
      ["CPU cores", info.cpuCores],
      ["Memory", `${(info.totalMemoryBytes / 1024 ** 3).toFixed(1)} GB`],
      [info.hypervisor.name, HYPERVISOR.get(info.hypervisor.available)],
    );
  }
  if (engine) {
    result.push(["Android engine", ENGINE[engine.state](engine)]);
  }
  return result;
});
</script>

<template>
  <ErrorNotice v-if="platform.error" title="Diagnostics problem" :error="platform.error" />
  <dl>
    <div v-for="[name, value] in rows" :key="name">
      <dt>{{ name }}</dt>
      <dd>{{ value }}</dd>
    </div>
  </dl>
</template>

<style scoped>
dl {
  margin: 0;
}

dl > div {
  display: flex;
  justify-content: space-between;
  gap: 24px;
  padding: 9px 0;

  & + div {
    border-top: 1px solid var(--border);
  }
}

dt {
  color: var(--text-muted);
}

dd {
  margin: 0;
  text-align: right;
  user-select: text;
}
</style>
