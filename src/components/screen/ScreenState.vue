<script setup>
import { computed, onUnmounted, ref, watch } from "vue";

import SplashScreen from "./SplashScreen.vue";

const LONG = 12_000;
const VERY_LONG = 150_000;

// Says what is going on while there is no picture of Android.
const props = defineProps({
  device: { type: Object, default: null },
  status: { type: String, default: undefined },
  // The devices are known, and this one is not among them.
  missing: { type: Boolean, required: true },
  pictured: { type: Boolean, required: true },
  // Android becomes a desktop, or a phone again.
  changing: { type: Boolean, default: false },
  dark: { type: Boolean, required: true },
  // Whether it is known if Android asks for a code, and whether it does.
  known: { type: Boolean, required: true },
  locked: { type: Boolean, required: true },
});
defineEmits(["wake", "power", "start", "devices"]);

const shown = computed(
  () =>
    ["running", "paused"].includes(props.status) &&
    props.known &&
    (props.locked || (props.pictured && !props.changing)),
);
const leaving = computed(() => ["stopping", "restarting"].includes(props.status));
const starting = computed(() => ["starting", "running"].includes(props.status));
// Most starts are over before anybody wonders. Only a long one says more.
const slow = ref(false);
const stuck = ref(false);
let timers = [];
watch(
  starting,
  (now) => {
    timers.forEach(clearTimeout);
    timers = [];
    slow.value = stuck.value = false;
    if (!now) return;
    timers = [
      setTimeout(() => (slow.value = true), LONG),
      setTimeout(() => (stuck.value = true), VERY_LONG),
    ];
  },
  { immediate: true },
);
onUnmounted(() => timers.forEach(clearTimeout));
const ended = computed(() => ["stopped", "failed"].includes(props.status));
</script>

<template>
  <!-- What comes next is there already, so nothing waits while it fades. -->
  <Transition name="splash">
  <SplashScreen
    v-if="!shown"
    :busy="starting || leaving || (!device && !missing)"
    :leaving="leaving"
  >
    <template v-if="missing">This device no longer exists.</template>
    <template v-else-if="leaving">{{ status === "restarting" ? "Restarting" : "Closing" }}</template>
    <template v-else-if="status === 'paused'">
      Android is paused.
      <button class="primary" @click="$emit('wake')">Continue</button>
    </template>
    <template v-else-if="changing">
      Setting up Android for its new shape. This happens only once.
    </template>
    <template v-else-if="starting">
      <template v-if="stuck && status === 'running'">
        Android runs, but its picture has not come. Close ThabiPhone and open it again.
        <button @click="$emit('devices')">Devices and settings</button>
      </template>
      <template v-else-if="stuck">
        Android needs longer than usual. If it cannot start, ThabiPhone says so after 10 minutes.
      </template>
      <template v-else-if="slow">Android starts from the beginning. This can take a minute.
        <template v-if="device?.processorDraws">
          This computer's graphics chip is too old for Android, so the processor draws. It works, but slower.
        </template>
      </template>
      <span v-else class="unseen">{{ device?.name ?? "Android" }} is starting</span>
    </template>
    <template v-else-if="ended">
      {{ device.problem ?? "Android is not running." }}
      <button v-if="status === 'failed' || !device.problem" class="primary" @click="$emit('start')">
        Start
      </button>
      <button @click="$emit('devices')">Devices and settings</button>
    </template>
  </SplashScreen>
  </Transition>
  <!-- A small card, because a film can have a dark scene. -->
  <div class="dark" role="status">
    <template v-if="shown && dark && !locked">
      The screen is dark.
      <button @click="$emit('power')">Press Power</button>
    </template>
  </div>
</template>

<style scoped>
.splash-leave-active {
  z-index: 2;
  pointer-events: none;
  transition: opacity 0.35s ease-out;
}

.splash-leave-to {
  opacity: 0;
}

.dark {
  position: absolute;
  display: grid;
  gap: 12px;
  justify-items: center;
  pointer-events: none;

  &:not(:empty) {
    padding: 14px 20px;
    border: 1px solid var(--border);
    border-radius: 12px;
    background: var(--raised);
    box-shadow: var(--shadow);
  }

  & button {
    pointer-events: auto;
  }
}
</style>
