<script setup>
import { computed, onMounted } from "vue";

import EmptyState from "../components/common/EmptyState.vue";
import ErrorNotice from "../components/common/ErrorNotice.vue";
import AvailableImage from "../components/images/AvailableImage.vue";
import InstalledImage from "../components/images/InstalledImage.vue";
import { useImagesStore } from "../stores/images.js";

const images = useImagesStore();
onMounted(images.load);

const installed = computed(() => images.overview?.installed ?? []);
const available = computed(() => images.overview?.available ?? []);
</script>

<template>
  <h1>Android Images</h1>
  <ErrorNotice v-if="images.error" title="Android image problem" :error="images.error" />

  <template v-if="images.overview">
    <EmptyState v-if="installed.length === 0" title="No Android images">
      <template v-if="available.length > 0">Download one to run Android.</template>
      <template v-else>ThabiPhone has no image for this computer yet.</template>
    </EmptyState>
    <section v-else>
      <h2 id="installed">Installed</h2>
      <p>The selected image is used for new devices.</p>
      <div class="card list" role="radiogroup" aria-labelledby="installed">
        <InstalledImage v-for="image in installed" :key="image.id" :image="image" />
      </div>
    </section>

    <section v-if="available.length > 0">
      <h2>Available to download</h2>
      <ul class="card list">
        <AvailableImage v-for="image in available" :key="image.id" :image="image" />
      </ul>
    </section>
  </template>
</template>

<style scoped>
section {
  max-width: 680px;
  margin-top: 28px;

  &:first-of-type {
    margin-top: 0;
  }
}

h2 {
  margin: 0 0 6px;
  font-size: 14px;
}

p {
  margin: 0;
  color: var(--text-muted);
}

.list {
  margin: 8px 0 0;
}
</style>
