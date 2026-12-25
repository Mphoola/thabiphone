<script setup>
import { nextTick, ref, useTemplateRef } from "vue";

import AppIcon from "../common/AppIcon.vue";

// Space that the menu leaves to the edge of the window.
const EDGE = 6;
const CHANGE = 300;

const emit = defineEmits(["toggle"]);

const menu = useTemplateRef("menu");
const name = ref("");
const groups = ref([]);
let before = null;

const buttons = () => [...menu.value.querySelectorAll("button")];

// Opens at the pointer, or at the middle of the button for the keyboard and for
// a button that is there for its menu. Every group is a list of { label, run }, some
// with an `icon`, and a switch also has `checked`.
async function show(event, title, actions) {
  const button = event.type === "click";
  const byKey = event.type === "keydown" || (button && event.detail === 0);
  const app = event.currentTarget.getBoundingClientRect();
  const x = byKey || button ? app.left + app.width / 2 : event.clientX;
  const y = byKey ? app.top + app.height / 2 : event.clientY;
  before = document.activeElement;
  name.value = title;
  groups.value = actions.filter((group) => group.length > 0);
  await nextTick();
  const element = menu.value;
  element.showPopover();
  const { offsetWidth: width, offsetHeight: height } = element;
  const left = Math.min(x, innerWidth - width - EDGE);
  // Above the pointer where there is no room below it, as in the dock.
  const under = button ? app.bottom + EDGE : y;
  const over = button ? app.top - height - EDGE : y - height;
  const top = under + height + EDGE > innerHeight ? over : under;
  element.style.left = `${Math.max(EDGE, left)}px`;
  element.style.top = `${Math.max(EDGE, top)}px`;
  if (byKey) buttons()[0].focus();
  else element.focus();
}

// The browser gives the focus back too, but not inside another popover.
function toggled({ newState }) {
  const { activeElement: focus, body } = document;
  if (newState === "closed" && (focus === body || menu.value.contains(focus))) before?.focus();
  emit("toggle", newState === "open");
}

function choose(action) {
  action.run();
  if (action.checked === undefined) return menu.value.hidePopover();
  // Long enough to see that the mark has changed.
  action.checked = !action.checked;
  setTimeout(() => menu.value?.hidePopover(), CHANGE);
}

function move(event) {
  const items = buttons();
  const index = items.indexOf(document.activeElement);
  const next = {
    ArrowDown: (index + 1) % items.length,
    ArrowUp: (index < 0 ? items.length : index + items.length) - 1,
    Home: 0,
    End: items.length - 1,
  }[event.key];
  // The menu lies inside other things that follow the arrows too.
  if (event.key.startsWith("Arrow") || next !== undefined) event.stopPropagation();
  if (event.key === "Tab") {
    event.preventDefault();
    menu.value.hidePopover();
  }
  if (next === undefined) return;
  event.preventDefault();
  items[next % items.length].focus();
}

defineExpose({ show });
</script>

<template>
  <div
    ref="menu"
    class="menu"
    popover
    role="menu"
    tabindex="-1"
    :aria-label="name"
    @toggle="toggled"
    @keydown="move"
    @contextmenu.prevent
  >
    <div v-for="(group, index) in groups" :key="index" role="group">
      <button
        v-for="action in group"
        :key="action.label"
        type="button"
        :role="action.checked === undefined ? 'menuitem' : 'menuitemcheckbox'"
        :aria-checked="action.checked"
        tabindex="-1"
        @click="choose(action)"
        @pointermove="$event.currentTarget.focus()"
      >
        <AppIcon v-if="action.icon" :name="action.icon" />{{ action.label }}
      </button>
    </div>
  </div>
</template>

<style scoped>
.menu {
  min-width: 168px;
  margin: 0;
  padding: 5px;
  inset: auto;
  border: 1px solid rgb(241 248 251 / 0.18);
  border-radius: 10px;
  outline: none;
  background: rgb(20 58 79 / 0.98);
  box-shadow: 0 8px 24px rgb(4 16 36 / 0.45);
  color: #f1f8fb;
}

[role="group"] + [role="group"] {
  margin-top: 5px;
  padding-top: 5px;
  border-top: 1px solid rgb(241 248 251 / 0.14);
}

button {
  display: block;
  width: 100%;
  padding: 3px 10px;
  border: 0;
  border-radius: 6px;
  outline: none;
  background: none;
  color: inherit;
  text-align: start;
  transition: none;

  & svg {
    margin: 2px 9px 2px 0;
    vertical-align: middle;
  }

  &[aria-checked]::before {
    display: inline-block;
    width: 1.3em;
    content: "";
  }

  &[aria-checked="true"]::before {
    content: "✓";
  }

  &:focus,
  &:hover:not(:disabled) {
    background: #2b7da6;
  }
}
</style>
