<script setup>
defineProps({
  name: { type: String, required: true },
  label: { type: String, required: true },
  // The one button that the Tab key reaches.
  current: { type: String, required: true },
  ready: { type: Boolean, required: true },
});
</script>

<template>
  <button
    type="button"
    :data-name="name"
    :aria-label="label"
    :data-label="label"
    :tabindex="current === name ? 0 : -1"
    :aria-disabled="!ready"
  >
    <slot />
  </button>
</template>

<style scoped>
button {
  position: relative;
  display: grid;
  flex: none;
  place-items: center;
  width: 42px;
  height: 42px;
  padding: 0;
  border-color: transparent;
  border-radius: 12px;
  background: none;
  color: inherit;

  &:hover {
    background: rgb(241 248 251 / 0.12);
  }

  &:focus-visible {
    outline: 2px solid #ffd27a;
    outline-offset: -2px;
  }

  &[aria-disabled="true"] {
    opacity: 0.4;
  }

  &[aria-expanded="true"] {
    background: rgb(241 248 251 / 0.18);
  }
}
</style>
