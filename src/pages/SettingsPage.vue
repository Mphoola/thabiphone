<script setup>
import PlatformDetails from "../components/common/PlatformDetails.vue";
import ThemePicker from "../components/common/ThemePicker.vue";
import AboutLicences from "../components/settings/AboutLicences.vue";
import ConnectionDetails from "../components/settings/ConnectionDetails.vue";
import DeveloperMode from "../components/settings/DeveloperMode.vue";
import NotificationChoice from "../components/settings/NotificationChoice.vue";
import { useSettingsStore } from "../stores/settings.js";

const settings = useSettingsStore();

async function saveSwitch({ target }) {
  await settings.save({ [target.name]: target.checked });
  // Return to the stored choice when saving failed.
  target.checked = settings[target.name];
}

const SLEEP_TIMES = { 0: "Never", 5: "After 5 minutes", 10: "After 10 minutes", 30: "After 30 minutes" };
async function saveSleep({ target }) {
  await settings.save({ sleepAfterMinutes: Number(target.value) });
  target.value = settings.sleepAfterMinutes;
}
</script>

<template>
  <h1>Settings</h1>
  <section class="card group">
    <h2>Appearance</h2>
    <ThemePicker />
  </section>
  <section class="card group">
    <h2>When ThabiPhone opens</h2>
    <label>
      <input
        type="checkbox"
        name="startLastDevice"
        :checked="settings.startLastDevice"
        :disabled="settings.startLastDevice === null"
        @change="saveSwitch"
      />
      Start the device I used last
    </label>
  </section>
  <section class="card group">
    <h2>When the phone window closes</h2>
    <label>
      <input
        type="checkbox"
        name="continueAndroid"
        :checked="settings.continueAndroid"
        :disabled="settings.continueAndroid === null"
        aria-describedby="continue-hint"
        @change="saveSwitch"
      />
      Save Android and continue there next time
    </label>
    <p id="continue-hint">
      Needs disk space, up to the size of the device's memory. Stop and Restart on the Devices page
      still shut Android down completely.
    </p>
  </section>
  <section class="card group">
    <h2>When you use another app</h2>
    <label>
      <input
        type="checkbox"
        name="ecoMode"
        :checked="settings.ecoMode"
        :disabled="settings.ecoMode === null"
        aria-describedby="eco-hint"
        @change="saveSwitch"
      />
      Eco mode
    </label>
    <p id="eco-hint">
      Android uses only this computer's economical cores, so the computer stays cool. It gets
      everything back as soon as you return, and keeps it while it plays sound.
    </p>
  </section>
  <section class="card group">
    <h2>When you do not use Android</h2>
    <label>
      Pause Android
      <select
        name="sleepAfterMinutes"
        :value="settings.sleepAfterMinutes"
        :disabled="settings.sleepAfterMinutes === null"
        aria-describedby="sleep-hint"
        @change="saveSleep"
      >
        <option v-for="(name, minutes) in SLEEP_TIMES" :key="minutes" :value="minutes">{{ name }}</option>
      </select>
    </label>
    <p id="sleep-hint">
      It wakes when you move the mouse over it. Android stays awake while it plays sound or downloads
      something, in Developer mode, and for the notifications you choose below. Messages and alarms
      wait until it wakes.
    </p>
  </section>
  <section class="card group">
    <h2>Files</h2>
    <label>
      <input
        type="checkbox"
        name="sharedFolder"
        :checked="settings.sharedFolder"
        :disabled="settings.sharedFolder === null"
        aria-describedby="shared-hint"
        @change="saveSwitch"
      />
      Shared folder
    </label>
    <p id="shared-hint">
      The folder ThabiPhone in your home folder and the folder ThabiPhone in Android get the same
      files. Deleting a file on one side leaves the copy on the other. When both sides changed a file,
      both versions stay.
    </p>
  </section>
  <section class="card group">
    <h2>When the phone window is minimized</h2>
    <label>
      <input
        type="checkbox"
        name="pauseWhenMinimized"
        :checked="settings.pauseWhenMinimized"
        :disabled="settings.pauseWhenMinimized === null"
        aria-describedby="pause-hint"
        @change="saveSwitch"
      />
      Pause Android
    </label>
    <p id="pause-hint">
      This saves processor time and battery. Downloads in Android pause too. Android stays awake while
      it plays sound, while files or apps are copied to it, and in Developer mode.
    </p>
  </section>
  <section class="card group">
    <h2>Notifications</h2>
    <NotificationChoice />
  </section>
  <section class="card group">
    <h2>Building Android apps</h2>
    <DeveloperMode />
  </section>
  <section class="card group">
    <h2>Android connection</h2>
    <ConnectionDetails />
  </section>
  <section class="card group">
    <h2>Diagnostics</h2>
    <PlatformDetails />
  </section>
  <section class="card group">
    <h2>About and licences</h2>
    <AboutLicences />
  </section>
</template>

<style scoped>
.group {
  max-width: 680px;
  margin-bottom: 14px;
  padding: 16px 18px;
}

label {
  display: flex;
  align-items: center;
  gap: 9px;
}

p {
  margin: 6px 0 0;
  color: var(--text-muted);
}

h2 {
  margin: 0 0 10px;
  font-size: 14px;
}
</style>
