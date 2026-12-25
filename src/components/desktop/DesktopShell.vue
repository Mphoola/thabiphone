<script setup>
import { computed, ref, toRef, useTemplateRef, watch } from "vue";

import { useAppActions } from "../../composables/useAppActions.js";
import { useArrows } from "../../composables/useArrows.js";
import { useBack } from "../../composables/useBack.js";
import { useDesktop } from "../../composables/useDesktop.js";
import { useFitting } from "../../composables/useFitting.js";
import { useMacApps } from "../../composables/useMacApps.js";
import { useRecents } from "../../composables/useRecents.js";
import { useTuckedDock } from "../../composables/useTuckedDock.js";
import { useWindowEdges } from "../../composables/useWindowEdges.js";
import { useWindows } from "../../composables/useWindows.js";
import { openApplication, openSharedFolder, showNetwork, showNotifications } from "../../services/backend.js";
import { useApplicationsStore } from "../../stores/applications.js";
import { useDevicesStore } from "../../stores/devices.js";
import InstallDialog from "../applications/InstallDialog.vue";
import AppDrawer from "./AppDrawer.vue";
import DesktopBar from "./DesktopBar.vue";
import DesktopDock from "./DesktopDock.vue";
import FitOffer from "./FitOffer.vue";
import RecentApps from "./RecentApps.vue";
import WallpaperPanel from "./WallpaperPanel.vue";

defineOptions({ inheritAttrs: false });

const props = defineProps({
  id: { type: String, required: true },
  name: { type: String, required: true },
  // Whether Android can take commands now.
  ready: { type: Boolean, required: true },
  fullscreen: { type: Boolean, required: true },
  // Whether Android shows its keyboard on the screen.
  keyboard: { type: Boolean, required: true },
  recording: { type: Number, default: null },
  // Whether the window is small and has only the picture.
  mini: { type: Boolean, default: false },
  // The groups of the power menu.
  power: { type: Array, required: true },
  // Runs an action and shows why it failed.
  attempt: { type: Function, required: true },
});
// "recent" is only declared, so that the button does not open Android's own screen too.
const emit = defineEmits(["back", "home", "recent", "mute", "screenshot", "keyboard", "fullscreen", "devices", "memory", "record", "locked", "mini", "told"]);

const applications = useApplicationsStore();
const dock = useTemplateRef("dock");
const drawer = useTemplateRef("drawer");
const dialog = useTemplateRef("dialog");
const wallpapers = useTemplateRef("wallpapers");
const drawerOpen = ref(false);
const id = toRef(props, "id");
const desktop = useDesktop({ id, ready: toRef(props, "ready"), attempt: props.attempt, onLeft: () => left(), onLocked: () => emit("locked") });
const { apps, windows, stale, online, front, docked, appOf, isOpen, loadApps, loadWindows, keep, arrange, close, closeAll, act } = desktop;
const devices = useDevicesStore();
const size = computed(() => devices.overview?.devices.find((device) => device.id === props.id)?.size ?? [1, 1]);
const { isHidden, isFirst } = useArrows({ windows, front, size });
const { wentBack, left } = useBack({ id, size, front, appOf, act, isHidden, isFirst });
const { offered, watchSize, fit, leave } = useFitting({ id, size, front, loadWindows, appOf, act });
// The desktop has taken the shape of its window, and apps that fill it with it.
watch(
  () => size.value.join(),
  () => (front.value?.maximized ? watchSize(front.value) : loadWindows()),
);
const { recentsShown, cards, showRecents, leaveRecents, closeEverything } = useRecents({ id, windows, size, appOf, loadWindows, closeAll });

function open(app) {
  leaveRecents();
  return desktop.open(app);
}
const { restore, toggle, minimize, resize, choose } = useWindows({ id, windows, front, appOf, act, open, onSize: watchSize });
const { outline } = useWindowEdges({ windows, stale, size, onResize: resize, onToggle: toggle });

function goBack() {
  wentBack();
  act(async () => emit("back"));
}
function goHome() {
  leaveRecents();
  act(async () => emit("home"));
}

// An app without a title bar of its own gets its buttons from the bar.
const whole = computed(() => (front.value?.maximized && !front.value.framed && appOf(front.value)) || null);
const { tucked } = useTuckedDock(() => Boolean(front.value?.maximized) && !recentsShown.value);

const { load: loadMacApps, actionsOf: onMac } = useMacApps({ attempt: props.attempt, tell: (text) => emit("told", text) });
const { moved, place, actionsFor } = useAppActions({ apps, docked, isOpen, open, close, keep, arrange, onMac });

// From a launcher on the Mac, also before the apps are known.
function launch(name) {
  const app = apps.value.find((one) => one.package === name);
  if (app) open(app);
  else if (apps.value.length === 0) watch(apps, () => launch(name), { once: true });
  // Android tells why it cannot.
  else act(() => openApplication(props.id, name));
}

function showDrawer() {
  drawer.value.show();
  // The desktop inside Android can have lost an app meanwhile.
  loadApps();
  loadMacApps();
}

async function install() {
  const file = await applications.choose(props.id);
  if (!file) return;
  // The list tells whether this replaces an app.
  await applications.load(props.id);
  dialog.value.open(file);
}

defineExpose({ launch, focus: () => dock.value?.focus() });
</script>

<template>
  <DesktopBar
    v-if="!mini"
    :id="id"
    v-bind="$attrs"
    class="above"
    :name="name"
    :ready="ready"
    :fullscreen="fullscreen"
    :online="online"
    :keyboard="keyboard"
    :recording="recording"
    :app="whole"
    @minimize="minimize(front)"
    @restore="restore(front)"
    @close="close(whole)"
    @fullscreen="emit('fullscreen')"
    @devices="emit('devices')"
    @install="install"
    @screenshot="emit('screenshot')"
    @memory="emit('memory')"
    @record="emit('record')"
    @mini="emit('mini')"
    @keyboard="emit('keyboard')"
    @mute="emit('mute')"
    @shared="attempt(openSharedFolder)"
    @notifications="attempt(() => showNotifications(id))"
    @network="act(() => showNetwork(id))"
  />
  <RecentApps
    v-if="ready && !mini && recentsShown"
    :id="id"
    :cards="cards"
    @open="open"
    @close="close"
    @close-all="closeEverything"
    @leave="recentsShown = false"
  />
  <FitOffer v-if="ready && !mini" :app="recentsShown ? null : offered" @fit="fit" @leave="leave" />
  <div v-if="outline" class="outline" :style="outline" />
  <DesktopDock
    v-if="ready && !mini"
    ref="dock"
    v-bind="{ ...$attrs, device: null }"
    class="dock"
    :tucked="tucked"
    :ready="ready"
    :apps="docked"
    :is-open="isOpen"
    :drawer-open="drawerOpen"
    :actions-for="actionsFor"
    @back="goBack"
    @home="goHome"
    @recent="showRecents"
    @drawer="showDrawer"
    @app="choose"
    @arrange="place"
  />
  <p class="moved" role="status">{{ moved }}</p>
  <AppDrawer
    ref="drawer"
    :apps="apps"
    :actions-for="actionsFor"
    :power="power"
    @open="open"
    @toggle="drawerOpen = $event"
    @wallpaper="wallpapers.show()"
  />
  <WallpaperPanel ref="wallpapers" :id="id" :act="act" />
  <InstallDialog
    ref="dialog"
    :installed="applications.list ?? []"
    @install="applications.install(id, $event)"
  />
</template>

<style scoped>
/* The page puts the bar above Android's picture. */
.above {
  order: -1;
}

/* They come with the desktop. The bar keeps its place, so nothing jumps. */
.above,
.dock {
  @media (prefers-reduced-motion: no-preference) {
    transition: opacity 0.35s ease-out, visibility 0.35s;
  }

  &.covered {
    opacity: 0;
    visibility: hidden;
    transition: none;
  }
}

.dock {
  position: absolute;
  bottom: 10px;
  left: 50%;
}

/* Only for a screen reader. */
.moved {
  position: absolute;
  width: 1px;
  height: 1px;
  margin: 0;
  overflow: hidden;
  clip-path: inset(50%);
}

.outline {
  position: fixed;
  box-sizing: border-box;
  border: 2px solid #ffd27a;
  border-radius: 4px;
  background: rgb(255 210 122 / 0.12);
  pointer-events: none;
}
</style>
