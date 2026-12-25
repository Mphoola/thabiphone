<script setup>
import { useTemplateRef } from "vue";

import ConfirmDialog from "../common/ConfirmDialog.vue";
import ApplicationIcon from "./ApplicationIcon.vue";
import { formatVersion } from "./format.js";

defineProps({
  app: { type: Object, required: true },
  removing: { type: Boolean, required: true },
});
defineEmits(["open", "uninstall"]);

const confirmation = useTemplateRef("confirmation");
</script>

<template>
  <li>
    <ApplicationIcon :app="app" />
    <div class="text">
      <h2>{{ app.name }}</h2>
      <p>{{ app.package }}, {{ formatVersion(app) }}</p>
    </div>
    <p v-if="removing" role="status">Uninstalling</p>
    <template v-else>
      <button :aria-label="`Open ${app.name}`" @click="$emit('open')">Open</button>
      <button :aria-label="`Uninstall ${app.name}`" @click="confirmation.open()">Uninstall</button>
    </template>
    <ConfirmDialog
      ref="confirmation"
      :title="`Uninstall ${app.name}?`"
      action="Uninstall"
      danger
      @confirm="$emit('uninstall')"
    >
      <p>This also deletes the app's data on this device. It cannot be undone.</p>
    </ConfirmDialog>
  </li>
</template>

<style scoped>
li {
  display: flex;
  align-items: center;
  gap: 12px;
  padding: 12px 0;
  border-bottom: 1px solid var(--border);
}

.text {
  flex: 1;
  min-width: 0;
}

h2 {
  margin: 0;
  font-size: 14px;
  overflow-wrap: anywhere;
}

p {
  margin: 0;
  color: var(--text-muted);
  overflow-wrap: anywhere;
}
</style>
