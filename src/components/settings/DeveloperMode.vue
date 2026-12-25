<script setup>
import { onMounted, onUnmounted, ref, useId } from "vue";

import * as backend from "../../services/backend.js";
import { useSettingsStore } from "../../stores/settings.js";

const EXPLANATIONS = {
  noPhone: "Start a phone, and your tools will find it.",
  noTools:
    "Android's own adb is not running on this computer. Run “adb devices” once, and the phone appears here.",
  asking:
    "Look at the phone's screen: tick “Always allow from this computer” and choose Allow. If no question is there, turn this switch off and on again.",
  ready: "Your tools can use the phone now.",
};

const settings = useSettingsStore();
const id = useId();
const view = ref({ state: "off", name: null });
const copied = ref("");
let timer;
let stopListening = () => {};

async function look() {
  view.value = await backend.getDeveloper();
}

async function save({ target }) {
  await settings.save({ developerMode: target.checked });
  // Return to the stored choice when saving failed.
  target.checked = settings.developerMode;
}

async function copy() {
  clearTimeout(timer);
  copied.value = "";
  try {
    await navigator.clipboard.writeText(view.value.name);
    copied.value = "Copied";
  } catch {
    copied.value = "Copy failed";
  }
  timer = setTimeout(() => (copied.value = ""), 2000);
}

onMounted(async () => {
  stopListening = await backend.onDeveloperChanged(look);
  await look();
});
onUnmounted(() => {
  clearTimeout(timer);
  stopListening();
});
</script>

<template>
  <label>
    <input
      type="checkbox"
      name="developerMode"
      :checked="settings.developerMode"
      :disabled="settings.developerMode === null"
      :aria-describedby="`${id}-hint`"
      @change="save"
    />
    Developer mode
  </label>
  <p :id="`${id}-hint`">
    Expo, React Native, Android Studio and adb find the running phone. While this is on, programs on
    this computer that you allow can control the phone.
  </p>
  <div v-if="settings.developerMode" class="state">
    <p role="status">{{ EXPLANATIONS[view.state] }}</p>
    <p v-if="view.name" class="name">
      Name of the phone: <code>{{ view.name }}</code>
      <button type="button" aria-label="Copy the name of the phone" @click="copy">Copy</button>
      <span role="status">{{ copied }}</span>
    </p>
    <p v-if="view.state === 'ready'">
      Port 8081 is connected for Metro, so <code>npx expo start</code> and then <kbd>a</kbd> is
      enough. Add other ports under Android connection.
    </p>
  </div>
</template>

<style scoped>
label {
  display: flex;
  align-items: center;
  gap: 6px;
}

p {
  margin: 6px 0 0;
  color: var(--text-muted);
}

.state {
  margin-top: 10px;
}

.name {
  display: flex;
  align-items: center;
  gap: 8px;
}

code {
  user-select: text;
}

button {
  min-height: 24px;
}
</style>
