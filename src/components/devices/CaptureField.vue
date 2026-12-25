<script setup>
import { useId } from "vue";

defineProps({
  // Whether the device exists already.
  editing: { type: Boolean, required: true },
});

const id = useId();
const camera = defineModel("camera", { type: Boolean, required: true });
const microphone = defineModel("microphone", { type: Boolean, required: true });
</script>

<template>
  <div class="field" role="group" aria-label="Camera and microphone" :aria-describedby="`${id}-hint`">
    <label><input v-model="camera" type="checkbox" name="camera" /> Camera</label>
    <label><input v-model="microphone" type="checkbox" name="microphone" /> Microphone</label>
    <p :id="`${id}-hint`">
      Apps in Android can then use the camera or microphone of your computer, if you allow it in Android
      too. macOS asks you the first time.
      <template v-if="editing">
        After a change, Android starts from the beginning once, and apps lose what they have not saved.
      </template>
    </p>
  </div>
</template>

<style scoped>
.field {
  margin-bottom: 14px;
}

label {
  display: block;
  font-weight: 550;
}

p {
  margin: 4px 0 0;
  color: var(--text-muted);
}
</style>
