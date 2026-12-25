<script setup>
import { ref, useTemplateRef } from "vue";

import AppIcon from "../common/AppIcon.vue";
import CaptureSign from "./CaptureSign.vue";
import AppMenu from "../desktop/AppMenu.vue";
import RecordingSign from "./RecordingSign.vue";

const props = defineProps({
  // Whether Android can take commands now.
  ready: { type: Boolean, required: true },
  fullscreen: { type: Boolean, required: true },
  // Whether Android shows its keyboard on the screen.
  keyboard: { type: Boolean, required: true },
  // When a recording began, while there is one.
  recording: { type: Number, default: null },
  // The device while it runs.
  device: { type: Object, default: null },
  // The groups of the power menu.
  power: { type: Array, required: true },
});
const emit = defineEmits([
  "back",
  "home",
  "recent",
  "louder",
  "quieter",
  "mute",
  "rotate",
  "screenshot",
  "record",
  "keyboard",
  "mini",
  "fullscreen",
  "devices",
]);

const groups = [
  { label: "Android", items: [
    { name: "back", label: "Back", android: true },
    { name: "home", label: "Home", android: true },
    { name: "recent", label: "Recent apps", android: true },
  ] },
  { label: "Sound", items: [
    { name: "louder", label: "Volume up", android: true },
    { name: "quieter", label: "Volume down", android: true },
    { name: "mute", label: "Mute or unmute", android: true },
  ] },
  { label: "Screen", items: [
    { name: "rotate", label: "Rotate", android: true },
    { name: "screenshot", label: "Screenshot", android: true },
    { name: "record", label: "Record the screen", android: true },
    { name: "keyboard", label: "On-screen keyboard", android: true, toggle: true },
    { name: "mini", label: "Mini window", android: true },
    { name: "fullscreen", label: "Full screen", toggle: true },
  ] },
  { label: "ThabiPhone", items: [
    { name: "devices", label: "Devices and settings", icon: "settings" },
    { name: "power", label: "Power", android: true, menu: true },
  ] },
];
const names = groups.flatMap((group) => group.items.map((item) => item.name));

// The toolbar is one stop for the Tab key, and the arrows move inside it.
const toolbar = useTemplateRef("toolbar");
const current = ref(names[0]);

function move(event) {
  const index = names.indexOf(current.value);
  const next = {
    ArrowDown: index + 1,
    ArrowUp: index - 1 + names.length,
    Home: 0,
    End: names.length - 1,
  }[event.key];
  if (next === undefined) return;
  event.preventDefault();
  current.value = names[next % names.length];
  toolbar.value.querySelector(`[data-name="${current.value}"]`).focus();
}

defineExpose({
  focus: () => toolbar.value.querySelector(`[data-name="${current.value}"]`).focus(),
});

const disabled = (item) => Boolean(item.android) && !props.ready;

const menu = useTemplateRef("menu");

function choose(event, item) {
  current.value = item.name;
  if (disabled(item)) return;
  if (item.menu) menu.value.show(event, item.label, props.power);
  else emit(item.name);
}
</script>

<template>
  <div
    ref="toolbar"
    role="toolbar"
    aria-label="Device"
    aria-orientation="vertical"
    @keydown="move"
  >
    <CaptureSign :device="device" />
    <RecordingSign v-if="recording" class="sign" :since="recording" @stop="emit('record')" />
    <div v-for="group in groups" :key="group.label" role="group" :aria-label="group.label">
      <button
        v-for="item in group.items"
        :key="item.name"
        type="button"
        :data-name="item.name"
        :aria-label="item.label"
        :title="item.label"
        :tabindex="current === item.name ? 0 : -1"
        :aria-disabled="disabled(item)"
        :aria-pressed="item.toggle ? props[item.name] : null"
        :aria-haspopup="item.menu ? 'menu' : null"
        @click="choose($event, item)"
      >
        <AppIcon :name="item.icon ?? item.name" />
      </button>
    </div>
    <AppMenu ref="menu" />
  </div>
</template>

<style scoped>
[role="toolbar"] {
  position: relative;
  display: flex;
  flex-direction: column;
  gap: 10px;
  width: 48px;
  min-height: 0;
  padding: 10px 6px;
  overflow-y: auto;
  border-left: 1px solid var(--border);
  background: var(--surface-sidebar);
}

/* It comes with Android's picture, and keeps its place until then. */
.covered {
  visibility: hidden;
}

[role="group"] {
  display: grid;
  gap: 4px;

  & + & {
    padding-top: 10px;
    border-top: 1px solid var(--border);
  }

  &:last-child {
    margin-top: auto;
  }
}

.sign.sign {
  min-height: 34px;
  padding: 4px 0;
  font-size: 0.75rem;
}

/* The turned phone is low. */
@media (height < 500px) {
  [role="toolbar"] {
    gap: 5px;
    padding-block: 5px;
  }

  [role="group"] {
    gap: 0;

    & + & {
      padding-top: 5px;
    }
  }
}

button {
  display: grid;
  place-items: center;
  min-width: 34px;
  min-height: 34px;
  padding: 0;
  border-color: transparent;
  background: none;

  &[aria-disabled="true"] {
    opacity: 0.4;
  }

  &[aria-pressed="true"] {
    background: var(--surface-selected);
    box-shadow: inset 0 0 0 1px var(--text-muted);
  }
}
</style>
