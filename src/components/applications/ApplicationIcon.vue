<script setup>
defineProps({ app: { type: Object, required: true } });
</script>

<template>
  <!-- The name is always next to it, so it says nothing to screen readers. -->
  <img v-if="app.icon" :src="app.icon" alt="" width="40" height="40" />
  <span v-else aria-hidden="true">{{ [...app.name][0] }}</span>
</template>

<style scoped>
img,
span {
  flex: none;
  width: 40px;
  height: 40px;
  border-radius: 10px;
}

img {
  object-fit: contain;
}

span {
  display: grid;
  place-items: center;
  background: var(--surface-selected);
  color: var(--text-muted);
  font-size: 18px;
  font-weight: 650;
  text-transform: uppercase;
}
</style>
