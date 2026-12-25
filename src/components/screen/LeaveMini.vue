<script setup>
import AppIcon from "../common/AppIcon.vue";
</script>

<template>
  <button type="button" aria-label="Back to the full window" title="Back to the full window">
    <AppIcon name="leave" />
  </button>
</template>

<style scoped>
button {
  position: absolute;
  top: 8px;
  right: 8px;
  display: grid;
  place-items: center;
  width: 30px;
  height: 30px;
  padding: 0;
  border-color: rgb(241 248 251 / 0.3);
  border-radius: 9px;
  background: rgb(11 48 68 / 0.85);
  color: #f1f8fb;
  opacity: 0;

  .page:hover &,
  &:focus-visible {
    opacity: 1;
  }
}
</style>
