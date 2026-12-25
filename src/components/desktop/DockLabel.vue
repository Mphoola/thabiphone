<script setup>
// The name of a button above the dock. The button tells the same to a screen reader.
defineProps({ label: { type: Object, default: null } });
defineEmits(["stay", "leave"]);
</script>

<template>
  <div
    v-if="label"
    class="label"
    aria-hidden="true"
    :style="{ left: `${label.x}px`, top: `${label.y}px` }"
    @pointerenter="$emit('stay')"
    @pointerleave="$emit('leave')"
  >
    {{ label.text }}
  </div>
</template>

<style scoped>
.label {
  position: fixed;
  z-index: 1;
  max-width: 240px;
  padding: 4px 10px;
  overflow: hidden;
  border: 1px solid rgb(241 248 251 / 0.18);
  border-radius: 8px;
  background: rgb(20 58 79 / 0.98);
  box-shadow: 0 6px 18px rgb(4 16 36 / 0.4);
  color: #f1f8fb;
  font-size: 13px;
  text-overflow: ellipsis;
  white-space: nowrap;
  translate: -50% calc(-100% - 12px);
}
</style>
