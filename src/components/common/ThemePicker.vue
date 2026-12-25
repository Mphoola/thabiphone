<script setup>
import { ref, watch } from "vue";

import { useSettingsStore } from "../../stores/settings.js";

const settings = useSettingsStore();

const options = [
  { value: "system", label: "System" },
  { value: "light", label: "Light" },
  { value: "dark", label: "Dark" },
];

const selected = ref(settings.theme);
watch(
  () => settings.theme,
  (theme) => (selected.value = theme),
);

async function save() {
  await settings.save({ theme: selected.value });
  // Return to the stored theme when saving failed.
  selected.value = settings.theme;
}
</script>

<template>
  <fieldset>
    <legend>Theme</legend>
    <div class="options">
      <label v-for="option in options" :key="option.value">
        <input
          v-model="selected"
          type="radio"
          name="theme"
          :value="option.value"
          @change="save"
        />
        {{ option.label }}
      </label>
    </div>
  </fieldset>
</template>

<style scoped>
fieldset {
  margin: 0;
  padding: 0;
  border: 0;
}

legend {
  margin-bottom: 4px;
  padding: 0;
}

.options {
  display: flex;
  gap: 18px;
}

label {
  display: flex;
  align-items: center;
  gap: 6px;
}
</style>
