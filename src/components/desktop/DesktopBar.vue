<script setup>
import AppIcon from "../common/AppIcon.vue";
import PhoneLogo from "../screen/PhoneLogo.vue";
import CaptureSign from "../screen/CaptureSign.vue";
import RecordingSign from "../screen/RecordingSign.vue";
import DesktopStatus from "./DesktopStatus.vue";
import DesktopClock from "./DesktopClock.vue";
import ResourceMeter from "./ResourceMeter.vue";

defineOptions({ inheritAttrs: false });

defineProps({
  id: { type: String, required: true },
  ready: { type: Boolean, required: true },
  name: { type: String, required: true },
  fullscreen: { type: Boolean, required: true },
  // Whether Android has a connection.
  online: { type: Boolean, required: true },
  // The app that fills the screen without a title bar of its own, as { name, icon }.
  app: { type: Object, default: null },
  // When a recording began, while there is one.
  recording: { type: Number, default: null },
  // The device while it runs.
  device: { type: Object, default: null },
});
const emit = defineEmits(["devices", "fullscreen", "minimize", "restore", "close", "record"]);
</script>

<template>
  <header :class="$attrs.class">
    <p class="name">
      <img v-if="app" :src="app.icon" alt="" width="22" height="22" />
      <PhoneLogo v-else class="logo" />
      {{ app?.name ?? name }}
    </p>
    <div class="end">
      <div v-if="app" class="window" role="group" :aria-label="app.name">
        <button
          v-for="action in ['Minimize', 'Restore', 'Close']"
          :key="action"
          type="button"
          :aria-label="`${action} ${app.name}`"
          :title="action"
          @click="emit(action.toLowerCase())"
        >
          <AppIcon :name="action.toLowerCase()" />
        </button>
      </div>
      <CaptureSign :device="device" />
      <RecordingSign v-if="recording" :since="recording" @stop="emit('record')" />
      <ResourceMeter :id="id" :ready="ready" />
      <button v-if="fullscreen" type="button" class="leave" @click="emit('fullscreen')">
        <AppIcon name="leave" />Exit full screen
      </button>
      <button v-else type="button" aria-label="Full screen" title="Full screen" @click="emit('fullscreen')">
        <AppIcon name="fullscreen" />
      </button>
      <button
        type="button"
        aria-label="Devices and settings"
        title="Devices and settings"
        @click="emit('devices')"
      >
        <AppIcon name="settings" />
      </button>
      <DesktopStatus v-bind="{ ...$attrs, class: null }" :ready="ready" :online="online" :recording="Boolean(recording)" @record="emit('record')" />
      <DesktopClock />
    </div>
  </header>
</template>

<style scoped>
header {
  display: grid;
  grid-template-columns: 1fr auto;
  gap: 12px;
  align-items: center;
  box-sizing: border-box;
  height: 44px;
  padding: 0 10px;
  background: #0b3044;
  color: #f1f8fb;
  color-scheme: dark;
}

.name {
  display: flex;
  gap: 8px;
  align-items: center;
  min-width: 0;
  margin: 0;
  overflow: hidden;
  font-weight: 600;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.logo {
  width: 22px;
}

.end {
  display: flex;
  gap: 4px;
  align-items: center;
}

.window {
  display: flex;
  gap: 2px;
  padding-inline-end: 10px;
  border-inline-end: 1px solid rgb(241 248 251 / 0.2);
}

img {
  border-radius: 5px;
}

/* Weak on purpose, so that a button can have a look of its own. */
.end :deep(button:not(:where([role="menuitem"]))) {
  display: grid;
  place-items: center;
  min-width: 32px;
  min-height: 28px;
  padding: 0;
  border-color: transparent;
  border-radius: 9px;
  background: none;
  color: #d5e6ee;

  &:hover {
    background: rgb(241 248 251 / 0.12);
  }

  &:disabled {
    opacity: 0.4;
  }

  &[aria-expanded="true"] {
    background: rgb(241 248 251 / 0.18);
  }
}

.end .leave {
  grid-auto-flow: column;
  gap: 6px;
  padding: 0 12px;
  background: rgb(241 248 251 / 0.16);
  color: #f1f8fb;
  font-weight: 600;
}
</style>
