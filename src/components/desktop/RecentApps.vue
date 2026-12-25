<script setup>
import { nextTick, onMounted, onUnmounted, useTemplateRef } from "vue";

import AppIcon from "../common/AppIcon.vue";
import WallpaperScene from "../screen/WallpaperScene.vue";

// The open apps, over the person's own wallpaper. Android has such a screen too,
// but it hides the wallpaper and cuts windows off.
defineProps({
  id: { type: String, required: true },
  // Each with its window, name, icon and last picture.
  cards: { type: Array, required: true },
});
const emit = defineEmits(["open", "close", "closeAll", "leave"]);

const panel = useTemplateRef("panel");
const focusFirst = () => (panel.value.querySelector(".open") ?? panel.value).focus();

async function close(card) {
  emit("close", card.app);
  await nextTick();
  focusFirst();
}

// Before Android gets the key.
function keydown(event) {
  if (event.key !== "Escape") return;
  event.preventDefault();
  event.stopImmediatePropagation();
  emit("leave");
}

onMounted(() => {
  window.addEventListener("keydown", keydown, true);
  focusFirst();
});
onUnmounted(() => window.removeEventListener("keydown", keydown, true));
</script>

<template>
  <section ref="panel" class="recents" tabindex="-1" aria-label="Recent apps" @click.self="emit('leave')">
    <WallpaperScene class="wallpaper" :device="id" />
    <ul v-if="cards.length > 0" @click.self="emit('leave')">
      <li v-for="card in cards" :key="card.window.task">
        <button type="button" class="open" @click="emit('open', card.app)">
          <span class="name"><img :src="card.app.icon" alt="" width="24" height="24" />{{ card.app.name }}</span>
          <span class="picture">
            <img v-if="card.picture" :src="card.picture" alt="" />
            <img v-else class="icon" :src="card.app.icon" alt="" width="64" height="64" />
          </span>
        </button>
        <button type="button" class="close" :aria-label="`Close ${card.app.name}`" title="Close" @click="close(card)">
          <AppIcon name="close" />
        </button>
      </li>
    </ul>
    <button v-if="cards.length > 0" type="button" class="all" @click="emit('closeAll')">
      <AppIcon name="close" />Close all
    </button>
    <p v-else role="status">No app is open.</p>
  </section>
</template>

<style scoped>
/* Below the bar, which has a height of 44 pixels, and behind the dock. */
.recents {
  position: fixed;
  inset: 44px 0 0;
  display: grid;
  place-content: safe center;
  box-sizing: border-box;
  padding: 24px 24px 92px;
  overflow: auto;
  outline: none;
  color: #f1f8fb;
  color-scheme: dark;
  isolation: isolate;
}

.wallpaper {
  z-index: -1;
  pointer-events: none;
}

ul {
  display: flex;
  flex-wrap: wrap;
  gap: 22px;
  justify-content: center;
  margin: 0;
  padding: 0;
  list-style: none;
}

li {
  position: relative;
}

button {
  border: 0;
  background: none;
  color: inherit;

  &:focus-visible {
    outline: 2px solid #ffd27a;
    outline-offset: 2px;
  }
}

.open {
  display: grid;
  width: 232px;
  padding: 0;
  overflow: hidden;
  border-radius: 14px;
  background: rgb(11 48 68 / 0.95);
  box-shadow: 0 12px 32px rgb(4 16 36 / 0.4);

  &:hover {
    background: #17506d;
  }
}

.name {
  display: flex;
  gap: 8px;
  align-items: center;
  padding: 9px 44px 9px 10px;
  overflow: hidden;
  font-weight: 600;
  text-overflow: ellipsis;
  white-space: nowrap;

  & img {
    border-radius: 6px;
  }
}

.picture {
  display: grid;
  place-items: center;
  height: 150px;
  background: rgb(4 16 36 / 0.45);

  & img:not(.icon) {
    width: 100%;
    height: 150px;
    object-fit: cover;
    object-position: top;
  }
}

.icon {
  border-radius: 16px;
}

.close {
  position: absolute;
  top: 6px;
  right: 6px;
  display: grid;
  place-items: center;
  width: 30px;
  min-height: 30px;
  padding: 0;
  border-radius: 8px;

  &:hover {
    background: rgb(241 248 251 / 0.18);
  }
}

.all {
  display: flex;
  gap: 8px;
  align-items: center;
  justify-self: center;
  margin-top: 24px;
  padding: 8px 18px 8px 14px;
  border-radius: 999px;
  background: rgb(11 48 68 / 0.95);
  box-shadow: 0 8px 24px rgb(4 16 36 / 0.35);
  font-weight: 600;

  &:hover:not(:disabled) {
    background: #17506d;
  }
}

p {
  padding: 12px 18px;
  border-radius: 12px;
  background: rgb(11 48 68 / 0.95);
}
</style>
