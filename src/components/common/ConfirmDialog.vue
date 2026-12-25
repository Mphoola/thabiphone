<script setup>
import { useId, useTemplateRef } from "vue";

defineProps({
  title: { type: String, required: true },
  action: { type: String, required: true },
  danger: { type: Boolean, default: false },
});
const emit = defineEmits(["confirm", "cancel"]);

const titleId = useId();
const dialog = useTemplateRef("dialog");

function open() {
  // Escape sets no value, so an earlier answer must not remain.
  dialog.value.returnValue = "";
  dialog.value.showModal();
}

function answer() {
  emit(dialog.value.returnValue === "confirm" ? "confirm" : "cancel");
}

defineExpose({ open });
</script>

<template>
  <dialog ref="dialog" :aria-labelledby="titleId" @close="answer">
    <h1 :id="titleId">{{ title }}</h1>
    <slot />
    <form method="dialog" class="buttons">
      <button value="cancel" autofocus>Cancel</button>
      <button value="confirm" :class="danger ? 'danger' : 'primary'">{{ action }}</button>
    </form>
  </dialog>
</template>

<style scoped>
dialog {
  width: min(440px, 90vw);
}

h1 {
  margin: 0 0 8px;
  font-size: 15px;
}
</style>
