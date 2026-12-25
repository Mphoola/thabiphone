<script setup>
import { useId } from "vue";

const props = defineProps({
  label: { type: String, required: true },
  choices: { type: Array, required: true },
  // The choices that are possible now. All of them if it is left out.
  possible: { type: Array, default: null },
  format: { type: Function, default: String },
});
const model = defineModel({ type: [String, Number], required: true });
const name = useId();

const isPossible = (choice) => props.possible?.includes(choice) ?? true;
</script>

<template>
  <fieldset>
    <legend>{{ label }}</legend>
    <label v-for="choice in choices" :key="choice" :class="{ impossible: !isPossible(choice) }">
      <input v-model="model" type="radio" :name="name" :value="choice" :disabled="!isPossible(choice)" />
      {{ format(choice) }}
    </label>
  </fieldset>
</template>

<style scoped>
fieldset {
  display: flex;
  flex-wrap: wrap;
  gap: 4px 16px;
  margin: 0 0 14px;
  padding: 0;
  border: 0;
}

legend {
  padding: 0 0 4px;
  font-weight: 550;
}

label {
  display: flex;
  align-items: center;
  gap: 6px;
}

.impossible {
  color: var(--text-muted);
}
</style>
