<script setup>
import { onMounted, useTemplateRef } from "vue";

import { NAMES, useUnlock } from "../../composables/useUnlock.js";
import AppIcon from "../common/AppIcon.vue";
import LockClock from "./LockClock.vue";
import PatternPad from "./PatternPad.vue";
import WallpaperScene from "./WallpaperScene.vue";

// The sign-in of a desktop. It lies over Android's own page, which is made for
// an upright phone. Android gets the code from here and checks it.
const props = defineProps({
  id: { type: String, required: true },
  // "pin", "password" or "pattern".
  kind: { type: String, required: true },
});
const emit = defineEmits(["opened", "failed"]);

const field = useTemplateRef("field");
const pad = useTemplateRef("pad");
const { checking, wrong, wait, hint, send } = useUnlock({
  id: props.id,
  kind: props.kind,
  onOpened: () => emit("opened"),
  onFailed: (error) => emit("failed", error),
  onAgain: () => focus(),
});

// The code leaves the page at once.
async function submit() {
  const text = field.value.value;
  field.value.value = "";
  if (text) await send({ text });
  focus();
}

function typed() {
  wrong.value = false;
  if (props.kind === "pin") field.value.value = field.value.value.replace(/\D/g, "");
}

const focus = () => (field.value ?? pad.value)?.focus();
onMounted(focus);
defineExpose({ focus });
</script>

<template>
  <section class="lock" aria-label="Android is locked" @click="focus">
    <div class="picture"><WallpaperScene :device="id" /></div>
    <LockClock />
    <form :class="{ wrong }" :aria-busy="checking" @submit.prevent="submit">
      <svg class="person" viewBox="0 0 88 88" aria-hidden="true">
        <circle cx="44" cy="44" r="43" />
        <circle cx="44" cy="35" r="13" />
        <path d="M20 68c3-12 12-18 24-18s21 6 24 18" />
      </svg>
      <h1>ThabiPhone</h1>
      <PatternPad v-if="kind === 'pattern'" ref="pad" :disabled="checking || wait > 0" @drawn="send({ pattern: $event })" />
      <div v-else class="entry">
        <!-- Nothing may keep this code, so it is not offered to a keychain. -->
        <input
          ref="field"
          type="password"
          name="code"
          autocomplete="off"
          :inputmode="kind === 'pin' ? 'numeric' : 'text'"
          :aria-label="`Your ${NAMES[kind]}`"
          :placeholder="`Enter ${NAMES[kind]}`"
          :aria-invalid="wrong"
          aria-describedby="lock-hint"
          :readonly="checking || wait > 0"
          @input="typed"
        />
        <button type="submit" aria-label="Unlock" :disabled="checking || wait > 0">
          <span v-if="checking" class="turning" />
          <AppIcon v-else name="next" />
        </button>
      </div>
      <p id="lock-hint" role="status">{{ hint }}</p>
    </form>
  </section>
</template>

<style scoped>
/* The words lie on any picture, so it has the even shade of the splash. */
.lock {
  position: fixed;
  inset: 0;
  z-index: 1;
  display: grid;
  grid-template-rows: auto 1fr;
  justify-items: center;
  overflow: hidden;
  padding: clamp(20px, 9vh, 96px) 24px clamp(16px, 8vh, 88px);
  color: #fff;
  color-scheme: dark;

  &::before {
    position: absolute;
    inset: 0;
    z-index: 1;
    background: rgb(4 16 36 / 0.4);
    content: "";
  }

  & > :not(:first-child) {
    position: relative;
    z-index: 2;
  }
}

/* Where Android draws it, so it stays still when the bar comes. The part above
   mirrors its sky. */
.picture {
  position: absolute;
  inset: 44px 0 0;
  -webkit-box-reflect: above -1px;
}

.person {
  width: clamp(48px, 15vh, 88px);
  fill: rgb(255 255 255 / 0.14);
  stroke: rgb(255 255 255 / 0.9);
  stroke-width: 2;
  stroke-linecap: round;

  & > :not(:first-child) {
    fill: none;
  }
}

form {
  display: grid;
  gap: 10px;
  justify-items: center;
  align-self: end;
  width: min(280px, 100%);
}

h1 {
  max-width: 100%;
  margin: 0 0 4px;
  overflow: hidden;
  padding-inline-start: 0.08em;
  font-size: 22px;
  font-weight: 300;
  letter-spacing: 0.08em;
  text-overflow: ellipsis;
  text-shadow: 0 1px 6px rgb(4 16 36 / 0.6);
  white-space: nowrap;
}

.entry {
  position: relative;
  width: 100%;
}

input[type="password"] {
  width: 100%;
  height: 38px;
  padding: 0 42px 0 18px;
  border: 1px solid rgb(255 255 255 / 0.3);
  border-radius: 19px;
  background: rgb(10 28 48 / 0.62);
  color: #fff;
  font-size: 15px;
  user-select: text;

  &::placeholder {
    color: rgb(255 255 255 / 0.78);
  }

  &:focus-visible {
    border-color: rgb(255 255 255 / 0.7);
    outline: 3px solid rgb(255 255 255 / 0.22);
    outline-offset: 0;
  }
}

.entry button {
  position: absolute;
  inset: 4px 4px 4px auto;
  display: grid;
  place-items: center;
  width: 30px;
  padding: 0;
  border: 0;
  border-radius: 50%;
  background: rgb(255 255 255 / 0.22);
  color: #fff;

  &:hover:not(:disabled) {
    background: rgb(255 255 255 / 0.36);
  }
}

p {
  min-height: 20px;
  margin: 0;
  font-weight: 500;
  text-align: center;
  text-shadow: 0 1px 6px rgb(4 16 36 / 0.7);
  text-wrap: balance;
}

.turning {
  width: 14px;
  height: 14px;
  border: 2px solid rgb(255 255 255 / 0.35);
  border-top-color: #fff;
  border-radius: 50%;
}

@media (prefers-reduced-motion: no-preference) {
  .turning {
    animation: turn 0.8s linear infinite;
  }

  .wrong > :is(.entry, .pad) {
    animation: shake 0.36s ease-in-out;
  }
}

@keyframes turn {
  to {
    rotate: 1turn;
  }
}

@keyframes shake {
  20%,
  60% {
    translate: -8px;
  }

  40%,
  80% {
    translate: 8px;
  }
}
</style>
