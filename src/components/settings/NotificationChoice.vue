<script setup>
import { computed, onMounted, ref, watch } from "vue";

import * as backend from "../../services/backend.js";
import { useDevicesStore } from "../../stores/devices.js";
import ApplicationIcon from "../applications/ApplicationIcon.vue";
import ErrorNotice from "../common/ErrorNotice.vue";

const devices = useDevicesStore();
const phone = computed(() => (devices.running?.resolution === "desktop" ? devices.running.id : null));
// Null until Rust has answered.
const notes = ref(null);
const apps = ref([]);
const error = ref(null);
const saving = ref(false);

async function attempt(action) {
  try {
    await action();
    error.value = null;
  } catch (caught) {
    error.value = caught;
  }
}

const load = async () => (notes.value = await backend.getNotes());

async function save(target, change) {
  saving.value = true;
  await attempt(async () => (notes.value = await backend.chooseNotes({ ...notes.value, ...change })));
  // Rust may have saved it before something failed.
  if (error.value) await load().catch(() => {});
  saving.value = false;
  // Return to the stored choice when saving failed.
  target.checked = target.name === "notifications" ? notes.value.on : notes.value.apps.includes(target.value);
}

const saveSwitch = ({ target }) => save(target, { on: target.checked });

function saveApp({ target }) {
  const others = notes.value.apps.filter((name) => name !== target.value);
  save(target, { apps: target.checked ? [...others, target.value] : others });
}

onMounted(() => attempt(load));
// Nothing is read from Android while the switch is off.
watch(
  () => notes.value?.on && phone.value,
  async (id) => {
    apps.value = [];
    if (!id) return;
    await attempt(async () => {
      const list = await backend.getLaunchables(id);
      if (id === phone.value) apps.value = list.toSorted((one, other) => one.name.localeCompare(other.name));
    });
  },
);
</script>

<template>
  <label>
    <input
      type="checkbox"
      name="notifications"
      :checked="notes?.on"
      :disabled="!notes || saving"
      aria-describedby="notes-hint notes-awake"
      @change="saveSwitch"
    />
    Show notifications of Android apps on this computer
  </label>
  <p id="notes-hint">
    ThabiPhone's desktop app in Android can then read Android's notifications. It passes on only those
    of the apps you choose, and keeps none. macOS asks you once whether ThabiPhone may show them. You
    only see “New notification” when an app marks its text as private, as most chat apps do, or when it
    looks like a one-time code.
  </p>
  <p id="notes-awake">
    While an app is chosen, Android does not pause when you do not use it or minimize its window. Eco
    mode still works.
  </p>
  <ErrorNotice v-if="error" class="problem" title="Notifications" :error="error" />
  <template v-if="notes?.on">
    <p v-if="!phone" role="status">Start a phone with the desktop screen to choose its apps.</p>
    <fieldset v-else :disabled="saving">
      <legend>Apps that may show notifications</legend>
      <label v-for="app in apps" :key="app.package">
        <input
          type="checkbox"
          name="notifyingApp"
          :value="app.package"
          :checked="notes.apps.includes(app.package)"
          @change="saveApp"
        />
        <ApplicationIcon :app="app" />
        {{ app.name }}
      </label>
    </fieldset>
  </template>
</template>

<style scoped>
label {
  display: flex;
  align-items: center;
  gap: 9px;
}

p {
  margin: 6px 0 0;
  color: var(--text-muted);
}

.problem {
  margin: 10px 0 0;
}

fieldset {
  display: grid;
  gap: 8px;
  max-height: 300px;
  margin: 12px 0 0;
  padding: 0;
  overflow-y: auto;
  border: 0;
}

/* The icon. The list can be long. */
fieldset label > :nth-child(2) {
  width: 26px;
  height: 26px;
  border-radius: 7px;
}

legend {
  margin-bottom: 8px;
  padding: 0;
}
</style>
