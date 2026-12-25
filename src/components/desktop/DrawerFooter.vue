<script setup>
import AppIcon from "../common/AppIcon.vue";

const emit = defineEmits(["power", "wallpaper"]);
</script>

<template>
  <footer>
    <button
      type="button"
      class="power"
      aria-label="Power"
      title="Power"
      aria-haspopup="menu"
      @click="emit('power', $event)"
    >
      <AppIcon name="power" />
    </button>
    <button type="button" class="wallpaper" @click="emit('wallpaper')">Change wallpaper</button>
  </footer>
</template>

<style scoped>
footer {
  display: flex;
  flex: none;
  align-items: center;
  justify-content: space-between;
  margin-top: auto;
  padding-top: 8px;
}

button {
  border-color: transparent;
  background: none;
  color: #b9d3df;

  &:hover {
    background: rgb(241 248 251 / 0.12);
  }

  &:focus-visible {
    outline: 2px solid #ffd27a;
    outline-offset: -2px;
  }
}

.power {
  display: grid;
  place-items: center;
  width: 34px;
  height: 34px;
  padding: 0;
  border-radius: 50%;
}
</style>
