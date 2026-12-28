<script setup>
import { computed, ref } from "vue";

import { openFirmwareSettings, restartComputer, switchOnVirtualization } from "../../services/backend.js";

// `{ code, message }` from Rust.
const { obstacle } = defineProps({ obstacle: { type: Object, required: true } });
const emit = defineEmits(["retry"]);

const waiting = ref(false);
const switched = ref(false);
const failure = ref(null);

const needsRestart = computed(() => switched.value || obstacle.code === "restart_needed");

async function attempt(work) {
  failure.value = null;
  waiting.value = true;
  try {
    await work();
  } catch (error) {
    failure.value = error;
  } finally {
    waiting.value = false;
  }
}

const switchOn = () =>
  attempt(async () => {
    switched.value = await switchOnVirtualization();
    if (!switched.value) emit("retry");
  });
const openSettings = () => attempt(openFirmwareSettings);
const restart = () => attempt(restartComputer);
</script>

<template>
  <div class="help">
    <p v-if="waiting" role="status">Windows is working on it. This can take a minute.</p>
    <template v-else-if="needsRestart">
      <p role="alert">
        Restart this computer once, so that Windows can start with what Android needs. Save your
        work in other apps first.
      </p>
      <p v-if="!switched" class="small">
        If you have restarted already, switch it on again.
      </p>
      <div class="buttons">
        <button class="primary" @click="restart">Restart now</button>
        <button v-if="!switched" @click="switchOn">Switch it on again</button>
      </div>
    </template>
    <template v-else-if="obstacle.code === 'windows_feature_off'">
      <p role="alert">{{ obstacle.message }}</p>
      <p class="small">
        Windows asks for your permission, and the computer has to restart once. BlueStacks before
        version 5.20 can have trouble with it, so update it first.
      </p>
      <div class="buttons">
        <button class="primary" @click="switchOn">Switch it on</button>
      </div>
    </template>
    <template v-else>
      <p role="alert">{{ obstacle.message }}</p>
      <p class="small">
        ThabiPhone can prepare Windows and restart into these settings. Windows asks for your
        permission. Save your work first, and take a photo of this name. Afterwards choose Save and
        Exit there, often F10.
      </p>
      <div class="buttons">
        <button class="primary" @click="openSettings">Restart into the settings</button>
        <button @click="emit('retry')">Try again</button>
      </div>
      <p v-if="failure" class="small">
        If the settings do not open by themselves, restart the computer and press F2, F10 or Delete
        several times while it starts.
      </p>
    </template>
    <p v-if="failure" class="small" role="alert">{{ failure.message }}</p>
  </div>
</template>

<style scoped>
.help {
  display: grid;
  gap: 12px;
  justify-items: center;
}

p {
  margin: 0;
}

.small {
  font-size: 0.9em;
}

.buttons {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
  justify-content: center;
}
</style>
