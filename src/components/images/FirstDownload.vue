<script setup>
import { computed } from "vue";

import { formatBytes } from "../common/format.js";

const props = defineProps({
  // From the images store: { available, freeBytes }
  overview: { type: Object, required: true },
});
defineEmits(["choose", "refresh"]);

const remaining = (image) => image.downloadBytes - image.receivedBytes;

function label(image) {
  const name = `${image.name} ${image.playStore ? "with" : "without"} the Play Store`;
  if (!remaining(image)) return `Install ${name}`;
  const verb = image.receivedBytes ? "Continue" : "Download";
  return `${verb} ${name} (${formatBytes(remaining(image))})`;
}

// Unknown free space is no reason to refuse. Rust checks again on the way.
const fits = (image) =>
  props.overview.freeBytes === null || props.overview.freeBytes >= image.neededBytes;

// Most people want the Play Store, so that one comes first.
const offers = computed(() =>
  props.overview.available.toSorted((one, other) => other.playStore - one.playStore),
);
const first = computed(() => offers.value[0]);
</script>

<template>
  <p v-if="first.playStore">With the Play Store you can install your apps as on any phone.</p>
  <p v-if="!fits(first)" class="problem" role="alert">
    Not enough free space: {{ first.name }} and your phone need {{ formatBytes(first.neededBytes) }},
    and {{ formatBytes(overview.freeBytes) }} are free.
  </p>
  <p v-else>
    Android and your phone need {{ formatBytes(first.neededBytes) }} of free space<template
      v-if="overview.freeBytes !== null"
      >, and {{ formatBytes(overview.freeBytes) }} are free</template
    >.
  </p>
  <div class="offers">
    <button
      v-for="image in offers"
      :key="image.id"
      :class="{ primary: image === first }"
      :disabled="!fits(image)"
      @click="$emit('choose', image.id)"
    >
      {{ label(image) }}
    </button>
    <button v-if="!fits(first)" @click="$emit('refresh')">Check the space again</button>
  </div>
  <p>
    Android comes from Google and is not part of ThabiPhone. By continuing, you accept Google's Android
    SDK licence:
    <span class="address">{{ first.licenseUrl }}</span>
  </p>
</template>

<style scoped>
p {
  margin: 0;
}

.offers {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 8px;
}

.problem {
  color: var(--danger);
}

.address {
  user-select: text;
}
</style>
