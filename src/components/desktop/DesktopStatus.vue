<script setup>
import { ref, useTemplateRef } from "vue";

import AppIcon from "../common/AppIcon.vue";
import AppMenu from "./AppMenu.vue";

const props = defineProps({
  ready: { type: Boolean, required: true },
  online: { type: Boolean, required: true },
  keyboard: { type: Boolean, required: true },
  recording: { type: Boolean, required: true },
});
const emit = defineEmits(["install", "screenshot", "keyboard", "mute", "notifications", "network", "memory", "record", "shared", "mini"]);

const more = () => [
  [
    { label: "Install an app from a file…", run: () => emit("install") },
    { label: "Shared folder", run: () => emit("shared") },
    { label: "Take a screenshot", run: () => emit("screenshot") },
    { label: props.recording ? "Stop recording" : "Record the screen", run: () => emit("record") },
    { label: "Mini window", run: () => emit("mini") },
    { label: "Free memory", run: () => emit("memory") },
  ],
  [{ label: "On-screen keyboard", checked: props.keyboard, run: () => emit("keyboard") }],
];
const menu = useTemplateRef("menu");
const menuOpen = ref(false);
// The menu closes by itself when its button is pressed again, and must stay closed then.
let wasOpen = false;
function showMore(event) {
  if (props.ready && !wasOpen) menu.value.show(event, "More", more());
  wasOpen = false;
}
</script>

<template>
  <div role="group" aria-label="Android">
    <button
      type="button"
      aria-label="More"
      title="More"
      aria-haspopup="menu"
      :aria-expanded="menuOpen"
      :disabled="!ready"
      @pointerdown="wasOpen = menuOpen"
      @click="showMore"
    >
      <AppIcon name="more" />
    </button>
    <button
      type="button"
      aria-label="Mute or unmute"
      title="Mute or unmute"
      :disabled="!ready"
      @click="emit('mute')"
    >
      <AppIcon name="mute" />
    </button>
    <button
      type="button"
      aria-label="Notifications"
      title="Notifications"
      :disabled="!ready"
      @click="emit('notifications')"
    >
      <AppIcon name="bell" />
    </button>
    <button
      type="button"
      :aria-label="online ? 'Network, connected' : 'Network, not connected'"
      :title="online ? 'Network: connected' : 'Network: not connected'"
      :disabled="!ready"
      @click="emit('network')"
    >
      <AppIcon :name="online ? 'online' : 'offline'" />
    </button>
    <AppMenu ref="menu" @toggle="menuOpen = $event" />
  </div>
</template>

<style scoped>
[role="group"] {
  display: flex;
  gap: 2px;
}
</style>
