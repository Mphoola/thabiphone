<script setup>
import { computed, ref, useTemplateRef } from "vue";

// Nine points to connect with the mouse, or with the arrow keys and Space.
const props = defineProps({ disabled: { type: Boolean, required: true } });
const emit = defineEmits(["drawn"]);

const SIZE = 210;
const CELL = SIZE / 3;
// How near to a point the pointer has to be.
const REACH = 25;
const place = (point) => ({ x: ((point % 3) + 0.5) * CELL, y: (Math.floor(point / 3) + 0.5) * CELL });
const POINTS = Array.from({ length: 9 }, (_, point) => ({ point, ...place(point) }));
const ARROWS = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] };

const pad = useTemplateRef("pad");
const drawn = ref([]);
const pointer = ref(null);
// The point that the keys are on, once they are used.
const current = ref(null);
const line = computed(() =>
  [...drawn.value.map(place), pointer.value].filter(Boolean).map(({ x, y }) => `${x},${y}`).join(" "),
);

// Android also takes a point that a straight line passes over.
function add(point) {
  if (drawn.value.includes(point)) return;
  const last = drawn.value.at(-1);
  const middle = (last + point) / 2;
  const [from, to] = [last, point].map((one) => [one % 3, Math.floor(one / 3)]);
  const passes = last !== undefined && from.every((value, axis) => (value + to[axis]) % 2 === 0);
  if (passes && !drawn.value.includes(middle)) drawn.value.push(middle);
  drawn.value.push(point);
}

function follow(event) {
  const { left, top, width } = pad.value.getBoundingClientRect();
  const scale = SIZE / width;
  const at = { x: (event.clientX - left) * scale, y: (event.clientY - top) * scale };
  pointer.value = at;
  const near = POINTS.find(({ x, y }) => Math.hypot(at.x - x, at.y - y) < REACH);
  if (near) add(near.point);
}

function begin(event) {
  if (props.disabled || event.button !== 0) return;
  pad.value.setPointerCapture(event.pointerId);
  drawn.value = [];
  current.value = null;
  follow(event);
}

function end() {
  if (!pointer.value) return;
  pointer.value = null;
  finish();
}

function finish() {
  const pattern = drawn.value;
  drawn.value = [];
  if (pattern.length > 0) emit("drawn", pattern);
}

function key(event) {
  if (props.disabled) return;
  const step = ARROWS[event.key];
  if (step) {
    const [x, y] = [(current.value ?? 4) % 3, Math.floor((current.value ?? 4) / 3)];
    const next = [x + step[0], y + step[1]].map((value) => Math.min(2, Math.max(0, value)));
    current.value = next[0] + 3 * next[1];
  } else if (event.key === " ") add((current.value ??= 4));
  else if (event.key === "Enter") finish();
  else if (event.key === "Escape") drawn.value = [];
  else return;
  event.preventDefault();
}

defineExpose({ focus: () => pad.value.focus() });
</script>

<template>
  <svg
    ref="pad"
    class="pad"
    :viewBox="`0 0 ${SIZE} ${SIZE}`"
    tabindex="0"
    role="application"
    aria-label="Your pattern. Move with the arrow keys, add a point with Space, and end with Enter."
    :aria-disabled="disabled"
    @pointerdown="begin"
    @pointermove="pointer && follow($event)"
    @pointerup="end"
    @pointercancel="end"
    @keydown="key"
  >
    <polyline :points="line" />
    <circle
      v-for="{ point, x, y } in POINTS"
      :key="point"
      :class="{ taken: drawn.includes(point), current: current === point }"
      :cx="x"
      :cy="y"
      r="7"
    />
  </svg>
</template>

<style scoped>
.pad {
  width: min(210px, 34vh);
  border-radius: 24px;
  touch-action: none;

  &:focus-visible {
    outline: 3px solid rgb(255 255 255 / 0.22);
  }

  &[aria-disabled="true"] {
    opacity: 0.5;
  }
}

circle {
  fill: #fff;
  fill-opacity: 0.85;

  &.taken {
    r: 10px;
    fill-opacity: 1;
  }

  &.current {
    stroke: #ffd27a;
    stroke-width: 3;
  }
}

polyline {
  fill: none;
  stroke: rgb(255 255 255 / 0.8);
  stroke-width: 5;
  stroke-linecap: round;
  stroke-linejoin: round;
}
</style>
