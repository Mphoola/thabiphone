<script setup>
import { computed, onMounted, useTemplateRef } from "vue";

import EmptyState from "../components/common/EmptyState.vue";
import ErrorNotice from "../components/common/ErrorNotice.vue";
import VirtualizationHelp from "../components/common/VirtualizationHelp.vue";
import DeviceDialog from "../components/devices/DeviceDialog.vue";
import DeviceItem from "../components/devices/DeviceItem.vue";
import ResourceMonitor from "../components/monitoring/ResourceMonitor.vue";
import { useDevicesStore } from "../stores/devices.js";
import { useImagesStore } from "../stores/images.js";
import { usePlatformStore } from "../stores/platform.js";

const platform = usePlatformStore();
const devices = useDevicesStore();
const images = useImagesStore();
const dialog = useTemplateRef("dialog");

const list = computed(() => devices.overview?.devices ?? []);
const usable = computed(() => (images.overview?.installed ?? []).filter((image) => !image.problem));
const loaded = computed(() => devices.overview && images.overview);

onMounted(images.load);
</script>

<template>
  <header>
    <h1>Devices</h1>
    <button v-if="loaded && usable.length > 0" class="primary" @click="dialog.open()">Create device</button>
  </header>
  <ErrorNotice v-if="devices.error" title="Device problem" :error="devices.error" />
  <ErrorNotice v-if="images.error" title="Android image problem" :error="images.error" />

  <EmptyState v-if="platform.engine?.state === 'notInstalled'" title="No engine installed">
    The part of ThabiPhone that runs Android is missing. Install ThabiPhone again.
  </EmptyState>
  <EmptyState v-else-if="platform.engine?.state === 'noAcceleration'" title="Android cannot run here">
    <VirtualizationHelp
      v-if="platform.info?.hypervisor.obstacle"
      :obstacle="platform.info.hypervisor.obstacle"
      @retry="platform.load"
    />
    <template v-else>{{ platform.engine.name }} is installed, but hardware acceleration is not available.</template>
  </EmptyState>

  <template v-if="loaded">
    <ul v-if="list.length > 0" class="card">
      <DeviceItem
        v-for="device in list"
        :key="device.id"
        :device="device"
        @edit="dialog.open(device)"
      />
    </ul>
    <EmptyState v-else-if="usable.length === 0" title="No Android image">
      A device needs an Android image. Get one under <RouterLink to="/images">Android Images</RouterLink>.
    </EmptyState>
    <EmptyState v-else-if="platform.engine?.state === 'ready'" title="No devices">
      Create a device to run Android on this computer.
    </EmptyState>
    <ResourceMonitor
      v-if="devices.running"
      :key="devices.running.id"
      :device="devices.running"
    />
    <DeviceDialog ref="dialog" :images="usable" :selected-image="images.overview.selected" />
  </template>
</template>

<style scoped>
header {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
}
</style>
