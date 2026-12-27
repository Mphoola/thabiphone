<script setup>
import { computed, onMounted, ref, useTemplateRef } from "vue";
import { useRoute } from "vue-router";

import InstallProgress from "../components/applications/InstallProgress.vue";
import DesktopShell from "../components/desktop/DesktopShell.vue";
import ErrorNotice from "../components/common/ErrorNotice.vue";
import LeaveMini from "../components/screen/LeaveMini.vue";
import PowerCover from "../components/screen/PowerCover.vue";
import ScreenCover from "../components/screen/ScreenCover.vue";
import ScreenMessage from "../components/screen/ScreenMessage.vue";
import ScreenToolbar from "../components/screen/ScreenToolbar.vue";
import { useFrames } from "../composables/useFrames.js";
import { useFullscreen } from "../composables/useFullscreen.js";
import { useInput } from "../composables/useInput.js";
import { useDesktopShape } from "../composables/useDesktopShape.js";
import { useDesktopChange } from "../composables/useDesktopChange.js";
import { useLock } from "../composables/useLock.js";
import { useKeyboard } from "../composables/useKeyboard.js";
import { useLaunched } from "../composables/useLaunched.js";
import { useMini } from "../composables/useMini.js";
import { useNotices } from "../composables/useNotices.js";
import { usePhoneTools } from "../composables/usePhoneTools.js";
import { usePhoneShape } from "../composables/usePhoneShape.js";
import { usePower } from "../composables/usePower.js";
import * as backend from "../services/backend.js";
import { useApplicationsStore } from "../stores/applications.js";
import { useDevicesStore } from "../stores/devices.js";

const route = useRoute();
const devices = useDevicesStore();
const applications = useApplicationsStore();

const canvas = useTemplateRef("canvas");
const box = useTemplateRef("box");
const toolbar = useTemplateRef("toolbar");
const cover = useTemplateRef("cover");
const id = computed(() => route.params.id);
const device = computed(() => devices.overview?.devices.find((item) => item.id === id.value));
// `App.vue` starts it as soon as everything is loaded.
const opening = computed(() => route.query.start !== undefined && "starting");
const status = computed(() => devices.pending[id.value] || opening.value || device.value?.status);
const paused = computed(() => status.value === "paused");
// A sleeping Android keeps its last picture, so it looks the same.
const running = computed(() => status.value === "running" || paused.value);

const desktop = computed(() => device.value?.resolution === "desktop");

const { message, tell } = useNotices();
const failure = ref(null);

const { keyboard, toggleKeyboard } = useKeyboard({ id, attempt });

const { screen, error: screenError, renew } = useFrames({ canvas, box, device, running });
const { listeners, press } = useInput({
  id,
  canvas,
  screen,
  onPaste: () => attempt(() => backend.paste(id.value)),
  onError: (error) => (failure.value = error),
});
const names = { back: "GoBack", home: "GoHome", recent: "AppSwitch", louder: "AudioVolumeUp", quieter: "AudioVolumeDown" };
const keys = Object.fromEntries(Object.entries(names).map(([name, key]) => [name, () => press(key)]));
const { wheel, ...touches } = listeners;
const { changing, prepared } = useDesktopChange({ id, running, renew, attempt });
usePhoneShape({ screen, device, desktop, onError: (error) => (failure.value = error) });
const error = computed(
  () => failure.value ?? screenError.value ?? devices.error ?? applications.error,
);

function openInstalled(app) {
  applications.installed = null;
  applications.open(id.value, app);
}

async function attempt(action) {
  try {
    await action();
    failure.value = null;
  } catch (caught) {
    failure.value = caught;
  }
}

const { lock, known, look, opened, covered } = useLock({ id, running, desktop, screen, changing, attempt });
const ready = computed(() => running.value && prepared.value && known.value && !lock.value);
const { wake, asleep, question, actions } = usePower({ id, running, paused, ready, look, restart: devices.restart, attempt });
useLaunched({ id, status, ready, desktop, toolbar, start: () => devices.start(id.value), wake, attempt, tell });

const { rotate, screenshot, free, record, recording } = usePhoneTools({ id, screen, attempt, tell });

// After a click, typing goes to Android again. The keyboard stays in the toolbar.
const returnFocus = (event) => event.detail > 0 && (cover.value.page ?? canvas.value).focus();

const fullscreen = ref(false);
const { mini, enter, leave } = useMini({ canvas, device, screen, desktop, fullscreen, attempt, tell });
useDesktopShape({
  id, box, device, attempt, mini, ready: computed(() => desktop.value && running.value && prepared.value),
});
const { resting, barShown, toggle, moved } = useFullscreen({ fullscreen, mini, id, canvas, toolbar, screen, running, desktop, attempt });

onMounted(() => devices.overview || devices.load());
</script>

<template>
  <div :class="['page', { fullscreen, resting, desktop, mini }]" @pointermove="moved">
    <section class="screen" :aria-label="device?.name">
      <ErrorNotice v-if="error" class="problem" title="Device problem" :error="error" />
      <div ref="box" class="box">
        <canvas
          v-show="running && screen.pictured"
          ref="canvas"
          tabindex="0"
          role="application"
          aria-label="Android screen"
          v-on="touches"
          @wheel.prevent="wheel"
          @contextmenu.prevent
        />
        <ScreenCover
          ref="cover"
          v-bind="{ status, device, screen, changing, known, lock }"
          :missing="Boolean(devices.overview) && !device"
          :leavable="fullscreen && covered"
          @leave="toggle"
          @devices="attempt(backend.showManager)"
          @wake="wake"
          @power="press('Power')"
          @start="devices.start(id)"
          @opened="opened"
          @failed="failure = $event"
        />
        <InstallProgress
          class="installation"
          :installing="applications.installing"
          :installed="applications.installed"
          @open="openInstalled"
        />
      </div>
      <ScreenMessage :text="message" :floating="fullscreen || mini" />
    </section>
    <LeaveMini v-if="mini" @click="leave" />
    <component
      :is="desktop ? DesktopShell : ScreenToolbar"
      v-if="desktop || !mini"
      ref="toolbar"
      v-bind="{ ...(desktop && { id, name: device.name, mini, attempt }), device: running ? device : null }"
      :class="{ shown: barShown, covered }"
      :ready="ready"
      :fullscreen="fullscreen"
      :keyboard="keyboard"
      :recording="recording"
      v-on="keys"
      :power="actions"
      @keyboard="toggleKeyboard"
      @devices="attempt(backend.showManager)"
      @mute="attempt(() => backend.toggleSound(id))"
      @rotate="rotate"
      @screenshot="screenshot"
      @memory="free"
      @record="record"
      @locked="asleep || attempt(look)"
      @fullscreen="toggle"
      @mini="enter"
      @told="tell"
      @click="returnFocus"
    />
    <PowerCover :asleep="asleep" :question="question" @answered="question = null" />
  </div>
</template>

<style scoped>
.page {
  /* The dock waits below the window's edge, and nobody may scroll to it. */
  position: relative;
  display: grid;
  overflow: clip;
  grid-template-columns: 1fr auto;
  height: 100vh;

  &.resting .screen {
    cursor: none;
  }
}

/* Android, and the rest on top of it while it is needed. */
.fullscreen {
  grid-template-columns: 1fr;
  overflow: hidden;
  background: var(--around, #000);

  & [role="toolbar"] {
    position: absolute;
    inset: 0 0 0 auto;

    @media (prefers-reduced-motion: no-preference) {
      transition: translate 0.2s ease-out;
    }

    &:not(.shown, :focus-within, :hover) {
      translate: 100%;
    }
  }
}

/* The bar of a desktop also stays in full screen: it holds the way out. On a
   screen of another shape, what is left looks like a part of it. */
.desktop {
  --around: #0b3044;

  grid-template: auto 1fr / 1fr;
}

/* Nothing but the picture. */
.mini {
  grid-template: 1fr / 1fr;
}

.screen {
  display: flex;
  flex-direction: column;
  min-width: 0;
  min-height: 0;
}

.problem {
  z-index: 3;
}

.box {
  position: relative;
  display: grid;
  flex: 1;
  place-items: center;
  min-height: 0;
  overflow: hidden;
}

canvas {
  touch-action: none;

  &:focus-visible {
    outline: none;
  }
}

.installation {
  position: absolute;
  inset: auto 8px 0;
}
</style>
