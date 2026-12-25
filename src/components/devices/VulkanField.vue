<script setup>
import { useId } from "vue";

const id = useId();
const allowed = defineModel({ type: Boolean, required: true });
</script>

<template>
  <div class="field">
    <label>
      <input v-model="allowed" type="checkbox" name="vulkan" :aria-describedby="`${id}-hint`" />
      Vulkan graphics for some games
    </label>
    <p :id="`${id}-hint`">
      Leave this off unless a game needs it. With it on, some apps keep your computer's processor busy
      until the device stops.
    </p>
  </div>
</template>

<style scoped>
.field {
  margin-bottom: 14px;
}

label {
  font-weight: 550;
}

p {
  margin: 4px 0 0;
  color: var(--text-muted);
}
</style>
