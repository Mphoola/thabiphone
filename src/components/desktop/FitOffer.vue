<script setup>
import AppIcon from "../common/AppIcon.vue";

// Offers to refresh an app that has kept its old size and may be in use.
defineProps({ app: { type: Object, default: null } });
defineEmits(["fit", "leave"]);
</script>

<template>
  <div role="status">
    <div v-if="app" class="offer">
      <img :src="app.icon" alt="" width="30" height="30" />
      <p><b>{{ app.name }} kept its old size</b>You may be writing or playing something, so it was not refreshed.</p>
      <button type="button" class="fit" @click="$emit('fit')">Refresh now</button>
      <button type="button" class="leave" aria-label="Leave it as it is" @click="$emit('leave')">
        <AppIcon name="close" />
      </button>
    </div>
  </div>
</template>

<style scoped>
.offer {
  position: absolute;
  bottom: 88px;
  left: 50%;
  z-index: 1;
  display: flex;
  gap: 12px;
  align-items: center;
  box-sizing: border-box;
  width: max-content;
  max-width: calc(100vw - 24px);
  padding: 10px 10px 10px 14px;
  border: 1px solid rgb(241 248 251 / 0.18);
  border-radius: 14px;
  background: rgb(20 58 79 / 0.98);
  box-shadow: 0 10px 28px rgb(4 16 36 / 0.45);
  color: #f1f8fb;
  color-scheme: dark;
  translate: -50%;
}

p {
  margin: 0;
  font-size: 13px;
}

b {
  display: block;
}

button {
  border-color: transparent;
  color: inherit;
}

.fit {
  background: #2b7da6;
  font-weight: 600;
}

.leave {
  display: grid;
  place-items: center;
  width: 30px;
  height: 30px;
  padding: 0;
  background: none;
}
</style>
