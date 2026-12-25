<script setup>
defineProps({
  text: { type: String, required: true },
  // Whether it lies on Android's picture, which has the whole window then.
  floating: { type: Boolean, required: true },
});
</script>

<template>
  <p v-if="text" :class="['message', { floating }]" role="status">{{ text }}</p>
</template>

<style scoped>
.message {
  margin: 0;
  padding: 6px 12px;
  border-top: 1px solid var(--border);
  color: var(--text-muted);
}

.floating {
  position: absolute;
  inset: auto 0 24px;
  justify-self: center;
  border-radius: 8px;
  background: var(--raised);
}
</style>
