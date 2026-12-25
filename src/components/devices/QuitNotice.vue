<script setup>
import { onMounted, onUnmounted, ref, useTemplateRef } from "vue";

import SplashScreen from "../screen/SplashScreen.vue";
import { forceQuit, onQuitFailed, onQuitting } from "../../services/backend.js";

const dialog = useTemplateRef("dialog");
const error = ref(null);
// Nothing moves in a dialog that nobody sees.
const closing = ref(false);
let stopListening = [];

function show(failure = null) {
  error.value = failure;
  closing.value = !failure;
  if (!dialog.value.open) dialog.value.showModal();
}

async function force() {
  try {
    await forceQuit();
  } catch (caught) {
    error.value = caught;
  }
}

onMounted(async () => {
  stopListening = await Promise.all([onQuitting(() => show()), onQuitFailed(show)]);
});
onUnmounted(() => stopListening.forEach((stop) => stop()));

// Escape cannot stop a shutdown that has begun.
const cancel = (event) => {
  if (!error.value) event.preventDefault();
};
</script>

<template>
  <dialog
    ref="dialog"
    :class="{ whole: !error }"
    :aria-label="error ? 'Android did not shut down' : 'Closing Android'"
    @cancel="cancel"
  >
    <template v-if="error">
      <h1>Android did not shut down</h1>
      <p role="alert">{{ error.message }}</p>
      <p>If you close it now, recent changes on the device can be lost.</p>
      <div class="buttons">
        <button autofocus @click="dialog.close()">Keep open</button>
        <button class="danger" @click="force">Close anyway</button>
      </div>
    </template>
    <SplashScreen v-else-if="closing" busy leaving>Closing</SplashScreen>
  </dialog>
</template>

<style scoped>
dialog {
  width: min(400px, 90vw);
}

.whole {
  width: 100vw;
  max-width: none;
  height: 100vh;
  max-height: none;
  padding: 0;
  border: 0;
  border-radius: 0;
}

h1 {
  margin: 0 0 8px;
  font-size: 15px;
}
</style>
