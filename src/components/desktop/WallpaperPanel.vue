<script setup>
import { ref, useTemplateRef } from "vue";

import { chooseWallpaper, moreWallpapers, setPhoto, setWallpaper } from "../../services/backend.js";
import { PHOTOS } from "../../services/photos.js";

const props = defineProps({
  id: { type: String, required: true },
  // Runs an action, shows why it failed, and looks at the windows again.
  act: { type: Function, required: true },
});

// The sky and the water of `Lake.java`.
const LAKES = [
  { light: "auto", name: "Follows the day", sky: ["#2f86d8", "#ff9a5c"], water: "#0b5f86" },
  { light: "dawn", name: "Lake at dawn", sky: ["#4a6fb0", "#ffc9a3"], water: "#2f5480" },
  { light: "day", name: "Lake by day", sky: ["#2f86d8", "#bfe4f7"], water: "#0b5f86" },
  { light: "dusk", name: "Lake at dusk", sky: ["#3b2f6e", "#ff9a5c"], water: "#33285e" },
  { light: "night", name: "Lake at night", sky: ["#050c1f", "#1b3a5e"], water: "#061322" },
];
const paint = ({ sky, water }) => ({
  background: `linear-gradient(${sky[0]}, ${sky[1]} 62%, ${water} 62%)`,
});

const panel = useTemplateRef("panel");
// The small photos are only there while the panel is open.
const isOpen = ref(false);

function show() {
  isOpen.value = true;
  panel.value.showPopover();
}

const hide = () => panel.value.hidePopover();

// The panel stays open for these, so that the person can compare them.
const setLake = (light) => props.act(() => setWallpaper(props.id, light));
const showPhoto = (photo) => props.act(() => setPhoto(props.id, photo));

function leaveTo(action) {
  hide();
  props.act(() => action(props.id));
}

defineExpose({ show });
</script>

<template>
  <div
    ref="panel"
    class="wallpapers"
    popover
    role="dialog"
    aria-labelledby="wallpaper-title"
    @toggle="isOpen = $event.newState === 'open'"
  >
    <h2 id="wallpaper-title">Wallpaper</h2>
    <ul>
      <li v-for="lake in LAKES" :key="lake.light">
        <button type="button" class="lake" @click="setLake(lake.light)">
          <span class="picture" :style="paint(lake)" />
          {{ lake.name }}
        </button>
      </li>
    </ul>
    <h3>Photos of Lake Malawi</h3>
    <ul class="photos">
      <li v-for="photo in isOpen ? PHOTOS : []" :key="photo.id">
        <button type="button" class="lake" @click="showPhoto(photo.id)">
          <img class="picture" :src="photo.small" alt="" />
          {{ photo.name }}
        </button>
      </li>
    </ul>
    <div class="others">
      <button type="button" @click="leaveTo(chooseWallpaper)">Choose a picture…</button>
      <button type="button" @click="leaveTo(moreWallpapers)">More in Android…</button>
      <button type="button" class="done" @click="hide">Done</button>
    </div>
  </div>
</template>

<style scoped>
.wallpapers {
  width: min(600px, 100vw - 32px);
  max-height: calc(100vh - 120px);
  margin: auto auto 82px;
  overflow-y: auto;
  padding: 14px;
  border: 1px solid rgb(241 248 251 / 0.14);
  border-radius: 14px;
  background: rgb(11 48 68 / 0.95);
  box-shadow: 0 16px 48px rgb(4 16 36 / 0.4);
  color: #f1f8fb;
  color-scheme: dark;
}

h2,
h3 {
  margin: 0 0 10px;
  font-size: 14px;
}

ul {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(100px, 1fr));
  gap: 6px;
  margin: 0 0 12px;
  padding: 0;
  list-style: none;
}

button {
  border-color: transparent;
  background: rgb(241 248 251 / 0.12);
  color: inherit;

  &:hover:not(:disabled) {
    background: rgb(241 248 251 / 0.2);
  }
}

.photos {
  grid-template-columns: repeat(auto-fit, minmax(126px, 1fr));
}

.lake {
  width: 100%;
  height: 100%;
  padding: 6px;
  background: none;
  font-size: 12px;
}

.picture {
  display: block;
  width: 100%;
  aspect-ratio: 16 / 10;
  margin-bottom: 6px;
  border-radius: 7px;
  object-fit: cover;
}

.others {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
}

.done {
  margin-inline-start: auto;
}
</style>
