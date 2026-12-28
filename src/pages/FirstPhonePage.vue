<script setup>
import { computed, onMounted, ref } from "vue";
import { useRouter } from "vue-router";

import VirtualizationHelp from "../components/common/VirtualizationHelp.vue";
import DownloadProgress from "../components/images/DownloadProgress.vue";
import FirstDownload from "../components/images/FirstDownload.vue";
import SplashScreen from "../components/screen/SplashScreen.vue";
import * as backend from "../services/backend.js";
import { isObstacle } from "../services/virtualization.js";
import { useDevicesStore } from "../stores/devices.js";
import { useImagesStore } from "../stores/images.js";

const TITLES = {
  no_android: "Android is missing",
  not_enough_space: "Not enough free space",
  windows_feature_off: "One step before Android can run",
  restart_needed: "One restart, then Android can run",
  virtualization_off: "This computer needs one setting for Android",
  acceleration_unavailable: "Android cannot run on this computer",
  engine_not_found: "ThabiPhone is incomplete",
  adb_missing: "ThabiPhone is incomplete",
};

const router = useRouter();
const devices = useDevicesStore();
const images = useImagesStore();

const working = ref(true);
const problem = ref(null);

const title = computed(() => {
  if (offer.value) return "One step, then your phone starts";
  return TITLES[problem.value.code] ?? "Your phone could not be created";
});

// The Androids that can be downloaded, if that is what is missing.
const offer = computed(
  () => problem.value?.code === "no_android" && images.overview?.available.length > 0,
);
const downloading = computed(() =>
  images.overview?.available.find((image) => image.id === images.download?.id),
);

async function createPhone() {
  working.value = true;
  try {
    const id = await backend.createFirstPhone();
    await devices.load();
    devices.start(id);
    await router.replace(`/devices/${id}`);
  } catch (caught) {
    problem.value = caught;
    if (caught.code === "no_android") await images.load();
  } finally {
    working.value = false;
  }
}

async function download(id) {
  await images.start(id);
  if (!images.error) await createPhone();
}

onMounted(createPhone);
</script>

<template>
  <main>
    <SplashScreen :busy="working">
      <h2 v-if="!working">{{ title }}</h2>
      <template v-if="working">Your phone is being prepared.</template>
      <template v-else-if="offer">
        <DownloadProgress v-if="downloading" :name="downloading.name" :download="images.download" />
        <template v-else>
          <p v-if="images.error" class="problem" role="alert">{{ images.error.message }}</p>
          <FirstDownload :overview="images.overview" @choose="download" @refresh="images.load" />
        </template>
      </template>
      <VirtualizationHelp v-else-if="isObstacle(problem)" :obstacle="problem" @retry="createPhone" />
      <template v-else>
        <p role="alert">{{ problem.message }}</p>
        <button class="primary" @click="createPhone">Try again</button>
      </template>
    </SplashScreen>
  </main>
</template>

<style scoped>
p {
  margin: 0;
}

.problem {
  color: var(--danger);
}
</style>
