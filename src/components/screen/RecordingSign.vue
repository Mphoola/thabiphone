<script setup>
import { onBeforeUnmount, ref } from "vue";

const props = defineProps({
  // When the recording began, in milliseconds.
  since: { type: Number, required: true },
});
const emit = defineEmits(["stop"]);

const now = ref(Date.now());
const timer = setInterval(() => (now.value = Date.now()), 1000);
onBeforeUnmount(() => clearInterval(timer));

function length() {
  const seconds = Math.max(0, Math.floor((now.value - props.since) / 1000));
  return `${Math.floor(seconds / 60)}:${String(seconds % 60).padStart(2, "0")}`;
}
</script>

<template>
  <button type="button" class="recording" aria-label="Stop recording" title="Stop recording" @click="emit('stop')">
    <span class="stop" />
    <span class="length" aria-hidden="true">{{ length() }}</span>
  </button>
</template>

<style scoped>
.recording.recording {
  display: flex;
  flex-wrap: wrap;
  gap: 2px 6px;
  align-items: center;
  justify-content: center;
  min-height: 28px;
  padding: 0 10px;
  border-color: transparent;
  border-radius: 9px;
  background: #c4212f;
  color: #fff;
  font-weight: 600;

  &:hover {
    background: #a81a27;
  }
}

.stop {
  width: 9px;
  height: 9px;
  border-radius: 2px;
  background: currentColor;
}

.length {
  font-variant-numeric: tabular-nums;
}
</style>
