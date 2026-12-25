<script setup>
import dawn from "../../../src-tauri/photos/sunbeams.webp";
import evening from "../../../src-tauri/photos/cape-sunset.webp";

// Fills the window while there is no picture of Android: the way in, and the
// way out. The name and the loader are always at the same place.
defineProps({
  // Something is going on that ends by itself.
  busy: { type: Boolean, default: false },
  // Android is going, not coming.
  leaving: { type: Boolean, default: false },
});
</script>

<template>
  <div :class="['splash', { leaving }]">
    <img :src="leaving ? evening : dawn" alt="" decoding="sync" />
    <div class="name">
      <h1>ThabiPhone</h1>
      <div :class="['loader', { busy }]" aria-hidden="true" />
    </div>
    <div class="state" role="status"><slot /></div>
  </div>
</template>

<style scoped>
.splash {
  --accent: #ffd27a;
  --on-accent: #2a1c00;
  --danger: #ffb4ab;
  --text: #fff;
  --text-muted: #e6edf2;

  position: fixed;
  inset: 0;
  display: grid;
  grid-template-rows: 1fr auto 1fr;
  justify-items: center;
  overflow: auto;
  isolation: isolate;
  background: #2b2d3a;
  color: #fff;
  color-scheme: dark;

  /* One even shade, so that white words can be read on any part. */
  &::before {
    position: fixed;
    inset: 0;
    background: rgb(4 16 36 / 0.5);
    content: "";
  }
}

img {
  position: fixed;
  z-index: -1;
  inset: 0;
  width: 100%;
  height: 100%;
  object-fit: cover;
}

.name {
  position: relative;
  display: grid;
  grid-row: 2;
  gap: clamp(20px, 4vh, 36px);
  justify-items: center;
}

/* The space after the last letter would push the name to the left. */
h1 {
  margin: 0;
  padding-inline-start: 0.08em;
  font-size: clamp(32px, min(8.4vh, 9vw), 76px);
  font-weight: 300;
  letter-spacing: 0.08em;
  line-height: 1.1;
}

/* It keeps its place when it has nothing to show. */
.loader {
  position: relative;
  width: clamp(120px, 15vw, 200px);
  height: 2px;
  overflow: hidden;
  border-radius: 1px;

  &.busy {
    background: rgb(255 255 255 / 0.28);
  }

  &.busy::after {
    position: absolute;
    inset: 0;
    width: 40%;
    border-radius: inherit;
    background: #fff;
    content: "";
  }
}

.state {
  position: relative;
  display: grid;
  grid-row: 3;
  gap: 12px;
  align-content: start;
  justify-items: center;
  box-sizing: border-box;
  width: min(420px, 100%);
  padding: clamp(14px, 3vh, 26px) 24px;
  color: var(--text-muted);
  font-size: 14px;
  overflow-wrap: anywhere;
  text-align: center;
  text-wrap: balance;

  /* Only for a screen reader. */
  & :deep(.unseen) {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
  }

  & :deep(h2) {
    margin: 0;
    color: #fff;
    font-size: 16px;
    font-weight: 600;
  }
}

@media (prefers-reduced-motion: no-preference) {
  .name,
  .state,
  .leaving {
    animation: come 0.3s ease-out;
  }

  .busy::after {
    animation: pass 1.8s linear infinite;
  }
}

/* Without motion, the loader is a still line. */
@media (prefers-reduced-motion: reduce) {
  .busy::after {
    width: 100% !important;
  }
}

@keyframes come {
  from {
    opacity: 0;
  }
}

@keyframes pass {
  from {
    transform: translateX(-100%);
  }

  to {
    transform: translateX(250%);
  }
}
</style>
