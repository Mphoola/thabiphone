<script setup>
import { computed, useId } from "vue";

import { dayPart, STARS } from "./lake.js";

// The lake in the light of this hour, with hills, a boat and the sun.
const props = defineProps({
  // One that the person has chosen, or "auto" for that of the hour.
  light: { type: String, default: "auto" },
});

const part = computed(() => (props.light === "auto" ? dayPart() : props.light));
const sky = useId();
const water = useId();
</script>

<template>
  <div :class="['lake', part]" aria-hidden="true">
    <svg viewBox="0 0 1600 900" preserveAspectRatio="xMidYMid slice">
      <defs>
        <linearGradient :id="sky" x2="0" y2="1">
          <stop class="high" />
          <stop class="low" offset="0.68" />
        </linearGradient>
      </defs>
      <rect width="1600" height="900" :fill="`url(#${sky})`" />
      <g v-if="part === 'night'" fill="#fff" opacity="0.7">
        <circle v-for="[x, y, r] in STARS" :key="`${x} ${y}`" :cx="x" :cy="y" :r="r" />
      </g>
      <g class="sun">
        <circle cx="1090" cy="330" r="150" opacity="0.18" />
        <circle cx="1090" cy="330" r="74" />
      </g>
      <defs>
        <linearGradient :id="water" x2="0" y2="1">
          <stop class="shallow" />
          <stop class="deep" offset="1" />
        </linearGradient>
      </defs>
      <path
        class="far"
        d="M0 575V470c90-30 150-70 230-60 60 8 90-70 170-90 50-12 80 10 120 6 70-8 110 60 190 80 90 24 160-26 250-10 100 18 150 70 260 60 130-12 240-60 380-50V575Z"
      />
      <path
        class="mid"
        d="M0 575v-55c120-20 220-60 330-40 120 22 190 70 320 72 80 2 130 10 170 23ZM1600 575V480c-120-10-190 34-290 48-90 12-170 20-230 47Z"
      />
      <rect y="556" width="1600" height="344" :fill="`url(#${water})`" />
      <path
        class="glints"
        d="M1010 588h160v5h-160zM1040 612h104v5h-104zM985 642h190v6H985zM1050 676h92v6h-92zM1015 716h150v7h-150z"
      />
      <g class="boat">
        <path d="M560 690c60 18 190 18 262-4-14 32-54 44-126 44-76 0-122-10-136-40Z" />
        <path d="M690 690v-46M690 660l58 62" fill="none" stroke-width="7" stroke-linecap="round" />
        <circle cx="690" cy="630" r="13" />
      </g>
      <path
        class="near"
        d="M0 900V800c180-50 330-10 480 40 70 24 130 44 190 60ZM1600 900V770c-150 0-280 40-420 130Z"
      />
    </svg>
  </div>
</template>

<style scoped>
.lake {
  position: absolute;
  inset: 0;
  overflow: hidden;
}

.day {
  --high: #2f86d8;
  --low: #bfe4f7;
  --far: #6fa3c4;
  --mid: #3f7a9c;
  --near: #17485f;
  --shallow: #49b3cf;
  --deep: #0b5f86;
  --sun: #fff3c4;
}

.dawn {
  --high: #4a6fb0;
  --low: #ffc9a3;
  --far: #a58aa8;
  --mid: #6b6690;
  --near: #2c3a5e;
  --shallow: #f0a98c;
  --deep: #2f5480;
  --sun: #ffe0a0;
}

.dusk {
  --high: #3b2f6e;
  --low: #ff9a5c;
  --far: #9a5a78;
  --mid: #5f3a66;
  --near: #261f45;
  --shallow: #f08656;
  --deep: #33285e;
  --sun: #ffc46b;
}

.night {
  --high: #050c1f;
  --low: #1b3a5e;
  --far: #1d3a55;
  --mid: #132a42;
  --near: #071523;
  --shallow: #1c4a68;
  --deep: #061322;
  --sun: #eef3ff;
}

svg {
  position: absolute;
  width: 100%;
  height: 100%;
}

/* A narrow window looks at the sun, not at the middle of the lake. */
@media (max-aspect-ratio: 1/1) {
  svg {
    left: 50%;
    width: auto;
    aspect-ratio: 16 / 9;
    translate: -68.1%;
  }
}

.high {
  stop-color: var(--high);
}

.low {
  stop-color: var(--low);
}

.shallow {
  stop-color: var(--shallow);
}

.deep {
  stop-color: var(--deep);
}

.sun,
.glints {
  fill: var(--sun);
}

.glints {
  opacity: 0.42;
}

.far {
  fill: var(--far);
}

.mid {
  fill: var(--mid);
}

.near,
.boat {
  fill: var(--near);
  stroke: var(--near);
}

.near,
.boat > :not([fill]) {
  stroke: none;
}

.boat {
  transform: translate(40px, 24px);

  @media (max-aspect-ratio: 1/1) {
    transform: translate(270px, 30px);
  }
}
</style>
