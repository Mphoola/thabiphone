<script setup>
import { useTemplateRef } from "vue";

import LockPage from "./LockPage.vue";
import ScreenState from "./ScreenState.vue";

// What lies over Android's picture: the way in, and what is going on while
// there is no picture.
defineProps({
  device: { type: Object, default: null },
  status: { type: String, default: undefined },
  missing: { type: Boolean, required: true },
  // `pictured` and `dark` of the shown screen.
  screen: { type: Object, required: true },
  changing: { type: Boolean, required: true },
  // Whether it is known if Android asks for a code, and for which one.
  known: { type: Boolean, required: true },
  lock: { type: String, default: null },
  // Full screen without the bar that has the way out.
  leavable: { type: Boolean, default: false },
});
defineEmits(["wake", "power", "start", "opened", "failed", "leave", "devices"]);

const page = useTemplateRef("page");
defineExpose({ page });
</script>

<template>
  <Transition name="lock">
    <LockPage
      v-if="lock"
      :id="device.id"
      ref="page"
      :kind="lock"
      @opened="$emit('opened')"
      @failed="$emit('failed', $event)"
    />
  </Transition>
  <ScreenState
    :status="status"
    :device="device"
    :missing="missing"
    :pictured="screen.pictured"
    :dark="screen.dark"
    :changing="changing"
    :known="known"
    :locked="Boolean(lock)"
    @wake="$emit('wake')"
    @power="$emit('power')"
    @start="$emit('start')"
    @devices="$emit('devices')"
  />
  <div v-if="leavable" class="edge">
    <button type="button" @click="$emit('leave')">Exit full screen</button>
  </div>
</template>

<style scoped>
/* The button comes when the pointer is at the upper edge. */
.edge {
  position: fixed;
  inset: 0 0 auto;
  z-index: 3;
  display: grid;
  justify-items: center;
  height: 56px;
  overflow: hidden;

  & button {
    align-self: center;
    border-color: transparent;
    border-radius: 14px;
    background: rgb(11 48 68 / 0.92);
    color: #f1f8fb;
    font-weight: 600;

    @media (prefers-reduced-motion: no-preference) {
      transition: translate 0.2s ease-out;
    }
  }

  &:not(:hover, :focus-within) button {
    translate: 0 -56px;
  }
}

.lock-leave-active {
  pointer-events: none;
  transition: opacity 0.4s ease-out;
}

.lock-leave-to {
  opacity: 0;
}
</style>
