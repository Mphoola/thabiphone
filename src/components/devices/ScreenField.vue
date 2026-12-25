<script setup>
import { computed, watch } from "vue";

import ChoiceField from "./ChoiceField.vue";
import { formatResolution } from "./format.js";

// Only this Android gives an app's window a title bar. Rust checks it too.
const DESKTOP_API = 34;

const props = defineProps({
  choices: { type: Array, required: true },
  usual: { type: String, required: true },
  image: { type: Object, default: undefined },
  // What the device has now. Null for a new one.
  before: { type: String, default: null },
});
const model = defineModel({ type: String, required: true });

const hasDesktop = computed(() => props.image?.api === DESKTOP_API);
const possible = computed(() =>
  props.choices.filter((choice) => choice !== "desktop" || hasDesktop.value),
);
const reshaped = computed(
  () => props.before && (props.before === "desktop") !== (model.value === "desktop"),
);

// Without the desktop, a phone is the usual choice.
const phone = computed(() => props.choices.find((choice) => choice !== "desktop"));
watch(
  [hasDesktop, model],
  ([has], [had]) => {
    if (!has && model.value === "desktop") model.value = phone.value;
    // The other image had no desktop, so nobody has decided against it.
    if (has && had === false && !props.before && model.value === phone.value) model.value = props.usual;
  },
  { immediate: true },
);
</script>

<template>
  <ChoiceField v-model="model" label="Screen" :choices="choices" :possible="possible" :format="formatResolution" />
  <p v-if="!hasDesktop" class="hint">Desktop with windows needs Android 14.</p>
  <p v-else-if="reshaped" class="hint">
    Your apps, accounts and files stay. The next start takes longer, once, because Android starts twice.
  </p>
</template>

<style scoped>
.hint {
  margin: -8px 0 14px;
  color: var(--text-muted);
}
</style>
