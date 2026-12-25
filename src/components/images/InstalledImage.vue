<script setup>
import { useTemplateRef } from "vue";

import { useImagesStore } from "../../stores/images.js";
import ConfirmDialog from "../common/ConfirmDialog.vue";
import { formatBytes } from "../common/format.js";
import { formatServices } from "./format.js";

defineProps({ image: { type: Object, required: true } });

const images = useImagesStore();
const confirmation = useTemplateRef("confirmation");
</script>

<template>
  <div class="image">
    <input
      :id="`image-${image.id}`"
      type="radio"
      name="image"
      :checked="images.overview.selected === image.id"
      :disabled="image.problem !== null"
      :aria-describedby="`details-${image.id}`"
      @click.prevent="images.select(image.id)"
    />
    <div class="text">
      <label :for="`image-${image.id}`">{{ image.name }}</label>
      <p :id="`details-${image.id}`">
        {{ image.abi }}, revision {{ image.revision }}, {{ formatServices(image) }},
        {{ formatBytes(image.sizeBytes) }}
        <span v-if="image.problem" class="problem">{{ image.problem }}</span>
      </p>
    </div>
    <span v-if="image.origin === 'androidSdk'" class="origin">From Android Studio</span>
    <template v-else>
      <button :aria-label="`Remove ${image.name}`" @click="confirmation.open()">Remove</button>
      <ConfirmDialog
        ref="confirmation"
        :title="`Remove ${image.name}?`"
        action="Remove"
        danger
        @confirm="images.remove(image.id)"
      >
        <p>
          This frees {{ formatBytes(image.sizeBytes) }}. To use the image again, you have to download
          it again.
        </p>
      </ConfirmDialog>
    </template>
  </div>
</template>

<style scoped>
.image {
  display: flex;
  align-items: center;
  gap: 14px;
  padding: 12px 0;

  & + .image {
    border-top: 1px solid var(--border);
  }
}

.text {
  flex: 1;
}

label {
  font-weight: 550;
}

p {
  margin: 0;
  color: var(--text-muted);
}

.problem {
  display: block;
  color: var(--danger);
}

.origin {
  color: var(--text-muted);
}
</style>
