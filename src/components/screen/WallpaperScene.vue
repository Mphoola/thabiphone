<script setup>
import { useWallpaper } from "../../composables/useWallpaper.js";
import LakeScene from "./LakeScene.vue";

// The wallpaper of a desktop where Android does not show it itself. It is the
// lake for a phone without a picture of its own.
const props = defineProps({ device: { type: String, required: true } });

const wallpaper = useWallpaper(() => props.device);
</script>

<template>
  <img v-if="wallpaper?.picture" class="still" :src="wallpaper.picture" alt="" />
  <LakeScene v-else-if="wallpaper !== undefined" :light="wallpaper?.lake" />
  <!-- The lake must not flash before another picture. -->
  <div v-else class="still" />
</template>

<style scoped>
.still {
  position: absolute;
  inset: 0;
  width: 100%;
  height: 100%;
  background: #0b3044;
  object-fit: cover;
}
</style>
