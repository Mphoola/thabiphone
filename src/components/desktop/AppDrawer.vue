<script setup>
import { computed, ref, useTemplateRef } from "vue";

import { useAppMenu } from "../../composables/useAppMenu.js";
import AppIcon from "../common/AppIcon.vue";
import AppMenu from "./AppMenu.vue";
import DrawerFooter from "./DrawerFooter.vue";

const props = defineProps({
  apps: { type: Array, required: true },
  // The groups of an app's menu.
  actionsFor: { type: Function, required: true },
  // The groups of the power menu.
  power: { type: Array, required: true },
});
const emit = defineEmits(["open", "toggle", "wallpaper"]);

const panel = useTemplateRef("panel");
const field = useTemplateRef("field");
const grid = useTemplateRef("grid");
const menu = useTemplateRef("menu");
const menuOf = useAppMenu((event, app) => menu.value.show(event, app.name, props.actionsFor(app, hide)));
// The apps go away with the choice.
const powerActions = () =>
  props.power.map((group) =>
    group.map(({ run, ...action }) => ({
      ...action,
      run: () => {
        hide();
        run();
      },
    })),
  );
const search = ref("");
const found = computed(() => {
  const words = search.value.trim().toLocaleLowerCase();
  return props.apps.filter((app) => app.name.toLocaleLowerCase().includes(words));
});

function show() {
  search.value = "";
  panel.value.showPopover();
  field.value.focus();
}

const hide = () => panel.value.hidePopover();

function choose(app) {
  if (!app) return;
  hide();
  emit("open", app);
}

// From the search field into the apps, and between them.
function move(event) {
  const items = [...(grid.value?.querySelectorAll("button") ?? [])];
  const index = items.indexOf(document.activeElement);
  const columns = items.filter((item) => item.offsetTop === items[0].offsetTop).length;
  const inField = index < 0;
  const next = {
    ArrowDown: inField ? 0 : index + columns,
    ArrowUp: inField ? undefined : index - columns,
    ArrowRight: inField ? undefined : index + 1,
    ArrowLeft: inField ? undefined : index - 1,
  }[event.key];
  if (next === undefined) return;
  event.preventDefault();
  if (next < 0) field.value.focus();
  else items[next]?.focus();
}

defineExpose({ show, hide });
</script>

<template>
  <div
    ref="panel"
    class="drawer"
    popover
    role="dialog"
    aria-label="All apps"
    @toggle="emit('toggle', $event.newState === 'open')"
    @keydown="move"
  >
    <label class="search">
      <AppIcon name="search" />
      <input
        ref="field"
        v-model="search"
        type="text"
        role="searchbox"
        aria-label="Search apps"
        placeholder="Search apps"
        autocomplete="off"
        spellcheck="false"
        @keydown.enter="choose(found[0])"
      />
    </label>
    <ul v-if="found.length > 0" ref="grid">
      <li v-for="app in found" :key="app.package + app.activity">
        <button
          type="button"
          aria-haspopup="menu"
          @click="!$event.ctrlKey && choose(app)"
          v-on="menuOf(app)"
        >
          <img :src="app.icon" alt="" width="48" height="48" />
          <span>{{ app.name }}</span>
        </button>
      </li>
    </ul>
    <p v-else role="status">{{ apps.length === 0 ? "The apps are still loading." : "No app has this name." }}</p>
    <DrawerFooter
      @power="menu.show($event, 'Power', powerActions())"
      @wallpaper="
        hide();
        emit('wallpaper');
      "
    />
    <AppMenu ref="menu" />
  </div>
</template>

<style scoped>
.drawer {
  box-sizing: border-box;
  width: min(640px, 100vw - 32px);
  /* Always the same, so that the search field stays where it is. */
  height: min(470px, 100vh - 150px);
  margin: auto auto 82px;
  padding: 14px;
  overflow: hidden;

  &:popover-open {
    display: flex;
    flex-direction: column;
  }
  border: 1px solid rgb(241 248 251 / 0.14);
  border-radius: 20px;
  background: rgb(11 48 68 / 0.95);
  box-shadow: 0 16px 48px rgb(4 16 36 / 0.4);
  color: #f1f8fb;
  color-scheme: dark;
}

.search {
  display: flex;
  flex: none;
  gap: 8px;
  align-items: center;
  height: 38px;
  margin-bottom: 10px;
  padding-left: 12px;
  border-radius: 9px;
  background: rgb(241 248 251 / 0.09);
  color: #b9d3df;

  &:focus-within {
    background: rgb(241 248 251 / 0.14);
  }

  & input {
    flex: 1;
    height: 100%;
    padding: 0 12px 0 0;
    border: 0;
    outline: none;
    background: none;
    color: #f1f8fb;
    font-size: 14px;

    &::placeholder {
      color: #b9d3df;
    }
  }
}

ul {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(92px, 1fr));
  gap: 6px;
  min-height: 0;
  margin: 0;
  padding: 0;
  overflow: auto;
  overscroll-behavior: contain;
  list-style: none;
}

li button {
  display: grid;
  gap: 6px;
  justify-items: center;
  align-content: start;
  width: 100%;
  height: 100%;
  padding: 10px 4px;
  border-color: transparent;
  border-radius: 14px;
  background: none;
  color: inherit;
  font-size: 12px;

  &:hover {
    background: rgb(241 248 251 / 0.12);
  }

  &:focus-visible {
    outline: 2px solid #ffd27a;
    outline-offset: -2px;
  }

  & img {
    border-radius: 12px;
  }

  & span {
    max-width: 100%;
    overflow-wrap: anywhere;
  }
}
</style>
