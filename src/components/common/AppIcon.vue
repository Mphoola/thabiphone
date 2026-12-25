<script setup>
defineProps({ name: { type: String, required: true } });

const paths = {
  device: "M7 2.5h6A1.5 1.5 0 0 1 14.5 4v12a1.5 1.5 0 0 1-1.5 1.5H7A1.5 1.5 0 0 1 5.5 16V4A1.5 1.5 0 0 1 7 2.5ZM9 15h2",
  apps: "M3.5 3.5h5v5h-5zM11.5 3.5h5v5h-5zM3.5 11.5h5v5h-5zM11.5 11.5h5v5h-5z",
  image: "M10 2.5 17 6v8l-7 3.5L3 14V6zM3 6l7 3.5L17 6M10 9.5v8",
  back: "M13 4 6 10l7 6z",
  home: "M10 4a6 6 0 1 0 0 12a6 6 0 1 0 0-12",
  recent: "M5 5h10v10H5z",
  louder: "M3 8v4h3l4 3.5v-11L6 8zM12.5 10h5M15 7.5v5",
  quieter: "M3 8v4h3l4 3.5v-11L6 8zM12.5 10h5",
  mute: "M3 8v4h3l4 3.5v-11L6 8zM13 8l4 4M17 8l-4 4",
  rotate: "M4.5 8.5A6 6 0 0 1 16 10M15.5 11.5A6 6 0 0 1 4 10M4.5 4.5v4h4M15.5 15.5v-4h-4",
  screenshot: "M3 6.5h3l1.5-2h5l1.5 2h3v9H3zM10 8.3a2.6 2.6 0 1 0 0 5.2a2.6 2.6 0 1 0 0-5.2",
  camera: "M3.5 6h8v8h-8zM11.5 9l5-2.5v7l-5-2.5",
  microphone: "M10 3a2.2 2.2 0 0 0-2.2 2.2v4a2.2 2.2 0 0 0 4.4 0v-4A2.2 2.2 0 0 0 10 3M5.5 9.2a4.5 4.5 0 0 0 9 0M10 13.7V17",
  record: "M10 3.5a6.5 6.5 0 1 0 0 13a6.5 6.5 0 1 0 0-13M10 8a2 2 0 1 0 0 4a2 2 0 1 0 0-4",
  keyboard: "M2.5 5.5h15v9h-15zM5.5 8.5h.01M8.5 8.5h.01M11.5 8.5h.01M14.5 8.5h.01M7 11.7h6",
  fullscreen: "M3.5 7.5v-4h4M12.5 3.5h4v4M16.5 12.5v4h-4M7.5 16.5h-4v-4",
  mini: "M17 8.5v-4H3v11h5.5M10.5 11h6.5v5h-6.5z",
  leave: "M7.5 3.5v4h-4M12.5 3.5v4h4M16.5 12.5h-4v4M3.5 12.5h4v4",
  install: "M10 3v9M6.5 8.5 10 12l3.5-3.5M4 13.5v3h12v-3",
  more: "M4.5 9.4a.6.6 0 1 0 .01 0M10 9.4a.6.6 0 1 0 .01 0M15.5 9.4a.6.6 0 1 0 .01 0",
  next: "M4 10h11.5M11 5.5l4.5 4.5-4.5 4.5",
  minimize: "M5 13.5h10",
  restore: "M4.5 7.5h8v8h-8zM7.5 7.5v-3h8v8h-3",
  close: "M5.5 5.5l9 9M14.5 5.5l-9 9",
  bell: "M5.5 13.5V9a4.5 4.5 0 0 1 9 0v4.5l1.5 1H4zM8.5 17h3",
  online: "M2.8 8a10.2 10.2 0 0 1 14.4 0M5.3 10.6a6.7 6.7 0 0 1 9.4 0M7.8 13.1a3.2 3.2 0 0 1 4.4 0M10 15.7h.01",
  offline: "M2.8 8a10.2 10.2 0 0 1 4-2.4M10 5a10.2 10.2 0 0 1 7.2 3M12.3 9.3a6.7 6.7 0 0 1 2.4 1.3M5.3 10.6a6.7 6.7 0 0 1 3-1.7M10 15.7h.01M4 3l12 14",
  search: "M8.7 3.5a5.2 5.2 0 1 0 0 10.4a5.2 5.2 0 1 0 0-10.4M12.6 12.6 17 17",
  power: "M10 3v6.5M6.3 5.3a6.3 6.3 0 1 0 7.4 0",
  lock: "M5 9h10v7.5H5zM7 9V6.5a3 3 0 0 1 6 0V9",
  sleep: "M16 11.9A6.4 6.4 0 0 1 8.1 4a6.4 6.4 0 1 0 7.9 7.9z",
  restart: "M15.6 7.5a6.2 6.2 0 1 0 .5 3.7M16 3.8v3.9h-3.9",
  settings: "M3 6h7M14 6h3M3 14h3M10 14h7M12 4v4M8 12v4",
};
</script>

<template>
  <svg viewBox="0 0 20 20" width="18" height="18" aria-hidden="true">
    <path :d="paths[name]" />
  </svg>
</template>

<style scoped>
svg {
  flex: none;
  fill: none;
  stroke: currentColor;
  stroke-width: 1.4;
  stroke-linecap: round;
  stroke-linejoin: round;
}
</style>
