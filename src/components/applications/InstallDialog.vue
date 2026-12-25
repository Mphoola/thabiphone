<script setup>
import { computed, nextTick, ref, useTemplateRef } from "vue";

import ConfirmDialog from "../common/ConfirmDialog.vue";
import { formatBytes } from "../common/format.js";
import ApplicationIcon from "./ApplicationIcon.vue";
import { formatAndroid, formatVersion } from "./format.js";

const props = defineProps({ installed: { type: Array, required: true } });
const emit = defineEmits(["install"]);

const dialog = useTemplateRef("dialog");
// What Rust read from the chosen file.
const file = ref(null);
const current = computed(() => props.installed.find((app) => app.package === file.value.package));

async function open(chosen) {
  file.value = chosen;
  await nextTick();
  dialog.value.open();
}

defineExpose({ open });
</script>

<template>
  <ConfirmDialog
    v-if="file"
    ref="dialog"
    :title="current ? `Replace ${current.name}?` : `Install ${file.name}?`"
    :action="current ? 'Replace' : 'Install'"
    @confirm="emit('install', file)"
  >
    <ApplicationIcon :app="file" />
    <dl>
      <dt>File</dt>
      <dd>{{ file.fileName }}, {{ formatBytes(file.bytes) }}</dd>
      <dt>App</dt>
      <dd>{{ file.name }}, {{ formatVersion(file) }}</dd>
      <template v-if="current">
        <dt>Installed</dt>
        <dd>{{ formatVersion(current) }}, its data stays</dd>
      </template>
      <dt>Package</dt>
      <dd>{{ file.package }}</dd>
      <template v-if="file.minimumApi">
        <dt>Needs</dt>
        <dd>{{ formatAndroid(file.minimumApi) }} or later</dd>
      </template>
      <template v-if="file.abis.length > 0">
        <dt>Processors</dt>
        <dd>{{ file.abis.join(", ") }}</dd>
      </template>
    </dl>
    <p>
      An app from an unknown source can be unsafe. Only install it if you trust where it came from.
    </p>
  </ConfirmDialog>
</template>

<style scoped>
dl {
  display: grid;
  grid-template-columns: auto 1fr;
  gap: 4px 14px;
  margin: 12px 0;
}

dt {
  color: var(--text-muted);
}

dd {
  margin: 0;
  overflow-wrap: anywhere;
  user-select: text;
}

p {
  margin: 0;
}
</style>
