<script setup>
import { ref } from "vue";

import * as backend from "../../services/backend.js";
import { PHOTOS } from "../../services/photos.js";
import ErrorNotice from "../common/ErrorNotice.vue";

const SOURCE = "https://github.com/Mphoola/thabiphone-engine";

// Null until the person opens the list: the texts are long.
const licences = ref(null);
const error = ref(null);
let loading = false;
const packages = ref(null);

async function load({ target }) {
  if (!target.open || licences.value || loading) return;
  loading = true;
  try {
    const [own, engine] = await Promise.all([import("../../../LICENSE?raw"), backend.getLicences()]);
    licences.value = [{ name: "ThabiPhone", text: own.default }, ...engine];
    error.value = null;
  } catch (caught) {
    error.value = caught;
  } finally {
    loading = false;
  }
}

async function loadPackages({ target }) {
  if (target.open) packages.value ??= (await import("virtual:notices")).default;
}
</script>

<template>
  <p>
    ThabiPhone. Copyright (C) 2026 Mphoola. It is free software under the GNU General Public License,
    version 3, and comes with no warranty. Its icon was drawn for ThabiPhone and has the same licence.
    The parts below have their own licences.
  </p>
  <p>
    ThabiPhone runs Android with its own build of the open-source Android Emulator, which contains QEMU
    under the GNU General Public License version 2, and with adb. Their source is public:
    <span class="address">{{ SOURCE }}</span>
  </p>
  <p>Android itself comes from Google and is not part of ThabiPhone.</p>
  <details class="photos">
    <summary>Photos of Lake Malawi</summary>
    <p>Everybody may use and share these photos under the licence named with each. ThabiPhone cropped them and made them smaller.</p>
    <ul>
      <li v-for="photo in PHOTOS" :key="photo.id">
        {{ photo.name }}: {{ photo.author }}, {{ photo.licence.name }}, cropped
        <span class="address">{{ photo.source }}</span>
        <span class="address">{{ photo.licence.address }}</span>
      </li>
    </ul>
  </details>
  <details class="texts" @toggle="load">
    <summary>Licence texts</summary>
    <ErrorNotice v-if="error" title="The licences cannot be read" :error="error" />
    <details v-for="licence in licences" :key="licence.name">
      <summary>{{ licence.name }}</summary>
      <pre tabindex="0" :aria-label="licence.name">{{ licence.text }}</pre>
    </details>
  </details>
  <details class="packages" @toggle="loadPackages">
    <summary>Open-source packages in ThabiPhone</summary>
    <pre v-if="packages" tabindex="0" aria-label="Open-source packages in ThabiPhone">{{ packages }}</pre>
  </details>
</template>

<style scoped>
p {
  margin: 0 0 8px;
  color: var(--text-muted);
}

.address,
pre {
  user-select: text;
}

.photos,
.texts {
  margin-bottom: 8px;
}

.photos {
  p {
    margin-top: 6px;
  }

  ul {
    margin: 0;
    padding-inline-start: 16px;
  }

  li {
    margin-bottom: 8px;
  }

  .address {
    display: block;
    color: var(--text-muted);
    font-size: 11px;
    overflow-wrap: anywhere;
  }
}

details details {
  margin: 6px 0 0 16px;
}

pre {
  max-height: 260px;
  margin: 6px 0;
  overflow: auto;
  font-size: 11px;
  white-space: pre-wrap;
}
</style>
