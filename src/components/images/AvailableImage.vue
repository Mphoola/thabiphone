<script setup>
import { computed, useTemplateRef } from "vue";

import { useImagesStore } from "../../stores/images.js";
import ConfirmDialog from "../common/ConfirmDialog.vue";
import { formatBytes } from "../common/format.js";
import DownloadProgress from "./DownloadProgress.vue";
import { formatServices } from "./format.js";

const props = defineProps({ image: { type: Object, required: true } });

const images = useImagesStore();
const confirmation = useTemplateRef("confirmation");
const deletion = useTemplateRef("deletion");

const download = computed(() =>
  images.download?.id === props.image.id ? images.download : null,
);
const transferring = computed(() => download.value?.stage === "downloading");

const complete = computed(() => props.image.receivedBytes >= props.image.downloadBytes);
const action = computed(() => {
  if (complete.value) return "Install";
  return props.image.receivedBytes > 0 ? "Continue download" : "Download";
});
</script>

<template>
  <li>
    <div class="row">
      <div class="text">
        <strong>{{ image.name }}</strong>
        <p>
          {{ image.abi }}, revision {{ image.revision }}, {{ formatServices(image) }},
          {{ formatBytes(image.downloadBytes) }} download
        </p>
        <p v-if="!download && image.receivedBytes > 0">
          {{ formatBytes(image.receivedBytes) }} already downloaded
        </p>
      </div>
      <button v-if="transferring" @click="images.cancel()">Cancel download</button>
      <template v-else-if="!download">
        <button
          v-if="image.receivedBytes > 0"
          :disabled="images.download !== null"
          @click="deletion.open()"
        >
          Delete file
        </button>
        <button class="primary" :disabled="images.download !== null" @click="confirmation.open()">
          {{ action }}
        </button>
      </template>
    </div>
    <DownloadProgress v-if="download" :name="image.name" :download="download" />
    <ConfirmDialog
      ref="confirmation"
      :title="`${complete ? 'Install' : 'Download'} ${image.name}?`"
      :action="complete ? 'Accept and install' : 'Accept and download'"
      @confirm="images.start(image.id)"
    >
      <p v-if="complete">
        The file from Google is on this computer already. ThabiPhone checks it before installing it.
      </p>
      <p v-else>
        The file comes from Google and is {{ formatBytes(image.downloadBytes) }}. ThabiPhone checks
        it before installing it.
      </p>
      <p>By continuing, you accept Google's Android SDK licence:</p>
      <p class="address">{{ image.licenseUrl }}</p>
      <p v-if="!image.googleServices">
        This image has no Google services. Apps that need Google Play, Google Maps or Google sign-in
        may not work.
      </p>
    </ConfirmDialog>
    <ConfirmDialog
      ref="deletion"
      title="Delete the downloaded file?"
      action="Delete"
      danger
      @confirm="images.discard(image.id)"
    >
      <p>
        This frees {{ formatBytes(image.receivedBytes) }}. The download starts from the beginning the
        next time.
      </p>
    </ConfirmDialog>
  </li>
</template>

<style scoped>
li {
  padding: 12px 0;
}

.row {
  display: flex;
  align-items: center;
  gap: 14px;
}

.text {
  flex: 1;

  p {
    margin: 0;
    color: var(--text-muted);
  }
}

strong {
  font-weight: 550;
}

.address {
  user-select: text;
}
</style>
