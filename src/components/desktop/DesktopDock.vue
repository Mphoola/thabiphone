<script setup>
import { computed, ref, useTemplateRef } from "vue";

import { useAppMenu } from "../../composables/useAppMenu.js";
import { useDockLabel } from "../../composables/useDockLabel.js";
import { useGlass } from "../../composables/useGlass.js";
import { useReorder } from "../../composables/useReorder.js";
import AppIcon from "../common/AppIcon.vue";
import AppMenu from "./AppMenu.vue";
import DockButton from "./DockButton.vue";
import DockLabel from "./DockLabel.vue";

const props = defineProps({
  ready: { type: Boolean, required: true },
  apps: { type: Array, required: true },
  isOpen: { type: Function, required: true },
  // The groups of an app's menu.
  actionsFor: { type: Function, required: true },
  drawerOpen: { type: Boolean, required: true },
  // Whether it makes room for an app that fills the screen.
  tucked: { type: Boolean, default: false },
});
const emit = defineEmits([
  "back",
  "home",
  "recent",
  "drawer",
  "app",
  "arrange",
]);

const android = [
  { name: "back", label: "Back" },
  { name: "home", label: "Home" },
  { name: "recent", label: "Recent apps" },
];
const names = computed(() => [
  ...android.map((item) => item.name),
  "drawer",
  ...props.apps.map((app) => app.package),
]);

// The dock is one stop for the Tab key, and the arrows move inside it.
const dock = useTemplateRef("dock");
const chosen = ref("back");
const menu = useTemplateRef("menu");
const menuOf = useAppMenu((event, app) => {
  if (props.ready) menu.value.show(event, app.name, props.actionsFor(app));
});
const current = computed(() => (names.value.includes(chosen.value) ? chosen.value : "back"));
const focus = () => dock.value.querySelector(`[data-name="${current.value}"]`).focus();

function move(event) {
  const index = names.value.indexOf(current.value);
  const next = {
    ArrowRight: index + 1,
    ArrowLeft: index - 1 + names.value.length,
    Home: 0,
    End: names.value.length - 1,
  }[event.key];
  if (next === undefined) return;
  event.preventDefault();
  chosen.value = names.value[next % names.value.length];
  focus();
}

function choose(name, ...details) {
  chosen.value = name;
  if (props.ready) emit(details.length > 0 ? "app" : name, ...details);
}

// The keyboard keeps the dock on the screen.
const focused = ref(false);
const away = computed(() => props.tucked && !focused.value);
const { native } = useGlass(dock, () => away.value);

// Only apps that stay in the dock have a place there.
const group = useTemplateRef("group");
const { dragged, listeners, click } = useReorder({
  group,
  names: () => props.apps.filter((app) => app.dock !== null).map((app) => app.package),
  onArrange: (...order) => emit("arrange", ...order),
});
const { label, listeners: labelling, stay, leave } = useDockLabel();
const lifted = (app) => dragged.value?.name === app.package;
defineExpose({ focus });
</script>

<template>
  <div
    ref="dock"
    :class="['dock', { native, away }]"
    role="toolbar"
    aria-label="Dock"
    @keydown="move"
    @focusin="focused = $event.target.matches(':focus-visible')"
    @focusout="focused = false"
    v-on="labelling"
  >
    <div class="controls" role="group" aria-label="Android">
      <DockButton
        v-for="item in android"
        :key="item.name"
        :name="item.name"
        :label="item.label"
        :current="current"
        :ready="ready"
        @click="choose(item.name)"
      >
        <AppIcon :name="item.name" />
      </DockButton>
      <DockButton
        name="drawer"
        label="All apps"
        :current="current"
        :ready="ready"
        aria-haspopup="dialog"
        :aria-expanded="drawerOpen"
        @click="choose('drawer')"
      >
        <AppIcon name="apps" />
      </DockButton>
    </div>
    <span role="separator" aria-orientation="vertical" />
    <div ref="group" class="apps" role="group" aria-label="Apps" @click.capture="click" v-on="listeners">
      <DockButton
        v-for="app in apps"
        :key="app.package"
        :class="{ open: isOpen(app), lifted: lifted(app) }"
        :style="lifted(app) && { translate: `${dragged.offset}px` }"
        :name="app.package"
        :label="app.name"
        :current="current"
        :ready="ready"
        :aria-label="isOpen(app) ? `${app.name}, open` : app.name"
        aria-haspopup="menu"
        @click="!$event.ctrlKey && choose(app.package, app)"
        v-on="menuOf(app)"
      >
        <img :src="app.icon" alt="" width="40" height="40" draggable="false" />
      </DockButton>
      <span v-if="dragged?.line != null" class="line" :style="{ left: `${dragged.line}px` }" />
    </div>
    <AppMenu ref="menu" />
    <Teleport to="body">
      <DockLabel :label="dragged ? null : label" @stay="stay" @leave="leave" />
    </Teleport>
  </div>
</template>

<style scoped>
/* As the dock of macOS: a piece of glass with a bright edge. The system makes
   the glass where it can, and CSS elsewhere. */
.dock {
  --glass: rgb(24 32 44 / 0.42);

  display: flex;
  gap: 8px;
  align-items: center;
  box-sizing: border-box;
  max-width: calc(100vw - 24px);
  padding: 5px 9px;
  overflow-x: auto;
  border: 1px solid rgb(255 255 255 / 0.24);
  border-radius: 22px;
  background: var(--glass);
  backdrop-filter: blur(24px) saturate(1.5);
  box-shadow: 0 8px 26px rgb(4 16 36 / 0.28);
  color: #fff;
  color-scheme: dark;
  scrollbar-width: none;
  translate: -50%;

  @media (prefers-reduced-motion: no-preference) {
    transition: translate 0.2s ease-out;
  }

  &.native {
    background: rgb(16 24 36 / 0.2);
    backdrop-filter: none;
  }

  /* An app that fills the screen has buttons at the lower edge too. The pointer
     brings the dock back there. */
  &.away {
    background: var(--glass);
    translate: -50% calc(100% + 20px);
  }

  @media (prefers-reduced-transparency: reduce) {
    --glass: rgb(24 32 44 / 0.97);
  }
}

.dock > [role="group"] {
  display: flex;
  gap: 2px;
}

/* Quieter than the apps. */
.controls > button:not(:hover, :focus-visible) {
  color: rgb(255 255 255 / 0.82);
}

[role="separator"] {
  flex: none;
  width: 1px;
  height: 34px;
  background: rgb(255 255 255 / 0.28);
}

img {
  border-radius: 10px;
}

.apps {
  position: relative;
}

.lifted {
  z-index: 1;
  scale: 1.08;
}

.line {
  position: absolute;
  top: 5px;
  bottom: 7px;
  width: 2px;
  border-radius: 1px;
  background: #ffd27a;
  pointer-events: none;
}

.open::after {
  position: absolute;
  bottom: -1px;
  width: 4px;
  height: 4px;
  border-radius: 50%;
  background: #fff;
  box-shadow: 0 0 2px rgb(0 0 0 / 0.6);
  content: "";
}
</style>
