<script setup>
import { nextTick, useTemplateRef, watch } from "vue";

import ConfirmDialog from "../common/ConfirmDialog.vue";

// What the power button asks, and the dark while Android sleeps.
const props = defineProps({
  asleep: { type: Boolean, required: true },
  // `{ title, text, action, run }`
  question: { type: Object, default: null },
});
const emit = defineEmits(["answered"]);

const dialog = useTemplateRef("dialog");
watch(
  () => props.question,
  async (question) => {
    if (!question) return;
    await nextTick();
    dialog.value.open();
  },
);

function answer(yes) {
  const { run } = props.question;
  emit("answered");
  if (yes) run();
}
</script>

<template>
  <ConfirmDialog
    v-if="question"
    ref="dialog"
    :title="question.title"
    :action="question.action"
    @confirm="answer(true)"
    @cancel="answer(false)"
  >
    <p>{{ question.text }}</p>
  </ConfirmDialog>
  <Transition name="dark">
    <div v-if="asleep" class="dark" role="status">
      <p>Sleeping. Click or press a key to wake the phone.</p>
    </div>
  </Transition>
</template>

<style scoped>
.dark {
  position: fixed;
  inset: 0;
  z-index: 5;
  display: grid;
  place-items: end center;
  background: rgb(3 9 18 / 0.94);

  & p {
    margin: 0 16px 40px;
    color: #9fb6c2;
    text-align: center;
  }
}

.dark-enter-active,
.dark-leave-active {
  @media (prefers-reduced-motion: no-preference) {
    transition: opacity 0.6s ease-out;
  }
}

.dark-leave-active {
  transition-duration: 0.3s;
}

.dark-enter-from,
.dark-leave-to {
  opacity: 0;
}
</style>
