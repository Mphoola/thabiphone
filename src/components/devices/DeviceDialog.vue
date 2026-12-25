<script setup>
import { computed, nextTick, ref, useId, useTemplateRef } from "vue";

import { useDevicesStore } from "../../stores/devices.js";
import ErrorNotice from "../common/ErrorNotice.vue";
import { formatServices } from "../images/format.js";
import CaptureField from "./CaptureField.vue";
import ChoiceField from "./ChoiceField.vue";
import { formatCores, formatMegabytes } from "./format.js";
import ScreenField from "./ScreenField.vue";
import VulkanField from "./VulkanField.vue";

const props = defineProps({
  // The images a new device can use.
  images: { type: Array, required: true },
  selectedImage: { type: String, default: null },
});

const devices = useDevicesStore();
const dialog = useTemplateRef("dialog");
const nameField = useTemplateRef("nameField");
const id = useId();

// Null for a new device.
const editing = ref(null);
const form = ref(null);
const error = ref(null);
const saving = ref(false);
const nameMissing = ref(false);

const choices = computed(() => devices.overview.choices);
const image = computed(() => props.images.find((item) => item.id === form.value.imageId));
const memory = computed(() =>
  choices.value.memoryMb.filter((choice) => choice >= (image.value?.minimumMemoryMb ?? 0)),
);

const storage = computed(() => choices.value.fittingStorageMb);

// More memory for Android is less for everything else on this computer.
const heavy = computed(() => form.value.memoryMb > choices.value.defaults.memoryMb);
const light = computed(() => form.value.memoryMb < choices.value.defaults.memoryMb);
// An Android with the Play Store if this computer can run it, and the lightest.
const suggested = computed(() => {
  const most = Math.max(...choices.value.memoryMb);
  const shops = props.images.filter((item) => item.playStore && item.minimumMemoryMb <= most);
  return (shops.length > 0 ? shops : props.images).reduce((best, item) =>
    item.minimumMemoryMb < best.minimumMemoryMb ? item : best,
  );
});
const heavier = computed(() =>
  props.images.find((item) => item.playStore && item.minimumMemoryMb > suggested.value.minimumMemoryMb),
);

async function open(device = null) {
  // The free space may have changed since the list was read.
  if (!device) await devices.load();
  const { defaults } = choices.value;
  editing.value = device;
  form.value = {
    name: device?.name ?? "",
    imageId: device?.imageId ?? props.selectedImage ?? suggested.value.id,
    ...Object.fromEntries(Object.keys(defaults).map((key) => [key, (device ?? defaults)[key]])),
  };
  keepMemoryPossible();
  error.value = null;
  nameMissing.value = false;
  await nextTick();
  dialog.value.showModal();
}

// Another image can need more memory than is chosen now.
function keepMemoryPossible() {
  if (memory.value.length > 0 && !memory.value.includes(form.value.memoryMb)) {
    const usual = choices.value.defaults.memoryMb;
    form.value.memoryMb = memory.value.includes(usual) ? usual : memory.value[0];
  }
}

const checkName = () => {
  nameMissing.value = form.value.name.trim() === "";
};

async function save() {
  checkName();
  if (nameMissing.value) {
    nameField.value.focus();
    return;
  }
  saving.value = true;
  try {
    const { imageId, storageMb, ...settings } = form.value;
    if (editing.value) await devices.update(editing.value.id, settings);
    else await devices.create({ imageId, storageMb, ...settings });
    dialog.value.close();
  } catch (caught) {
    error.value = caught;
  } finally {
    saving.value = false;
  }
}

defineExpose({ open });
</script>

<template>
  <dialog ref="dialog" :aria-labelledby="`${id}-title`">
    <form v-if="form" novalidate @submit.prevent.stop="save">
      <h1 :id="`${id}-title`">{{ editing ? "Edit device" : "Create device" }}</h1>
      <ErrorNotice v-if="error" title="The device was not saved" :error="error" />
      <div class="field">
        <label :for="`${id}-name`">Name</label>
        <input
          :id="`${id}-name`"
          ref="nameField"
          v-model="form.name"
          name="name"
          maxlength="50"
          autocomplete="off"
          required
          autofocus
          :aria-invalid="nameMissing"
          :aria-describedby="nameMissing ? `${id}-name-error` : null"
          @change="checkName"
          @input="nameMissing = false"
        />
        <p v-if="nameMissing" :id="`${id}-name-error`" class="problem" role="alert">Enter a name.</p>
      </div>
      <div v-if="!editing" class="field">
        <label :for="`${id}-image`">Android image</label>
        <select :id="`${id}-image`" v-model="form.imageId" name="image" @change="keepMemoryPossible">
          <option v-for="item in images" :key="item.id" :value="item.id">
            {{ item.name }} ({{ item.abi }}, {{ formatServices(item) }})
          </option>
        </select>
        <p v-if="suggested.playStore && heavier && image === suggested" class="hint">
          Recommended: it has the Play Store and needs less memory than {{ heavier.name }}.
        </p>
      </div>
      <p v-if="memory.length === 0" class="problem">
        This image needs more memory than this computer can give a device.
      </p>
      <ChoiceField v-model="form.memoryMb" label="Memory" :choices="memory" :format="formatMegabytes" />
      <p v-if="heavy" class="hint memory">
        Android can take all of this memory from your computer.
        {{ formatMegabytes(choices.defaults.memoryMb) }} is recommended<template
          v-if="image?.minimumMemoryMb > choices.defaults.memoryMb"
        >, but this Android image needs at least {{ formatMegabytes(image.minimumMemoryMb) }}</template>.
      </p>
      <p v-else-if="light" class="hint memory">
        This saves memory on your computer, but Android closes apps in the background sooner.
      </p>
      <ChoiceField v-model="form.cpuCores" label="Processor" :choices="choices.cpuCores" :format="formatCores" />
      <ScreenField
        v-model="form.resolution"
        :choices="choices.resolutions"
        :usual="choices.defaults.resolution"
        :image="image"
        :before="editing?.resolution"
      />
      <ChoiceField
        v-model="form.frameRate"
        label="Frame rate"
        :choices="choices.frameRates"
        :format="(rate) => `${rate} FPS`"
      />
      <VulkanField v-model="form.vulkan" />
      <CaptureField
        v-model:camera="form.camera"
        v-model:microphone="form.microphone"
        :editing="Boolean(editing)"
      />
      <ChoiceField
        v-if="!editing"
        v-model="form.storageMb"
        label="Storage"
        :choices="choices.storageMb"
        :possible="storage"
        :format="formatMegabytes"
      />
      <p v-if="!editing && storage.length === 0" class="problem storage">
        This computer has too little free space for a new device. Free some space and open this again.
      </p>
      <p v-else-if="!editing && storage.length < choices.storageMb.length" class="hint storage">
        This computer has too little free space for the larger sizes.
      </p>
      <p v-if="!editing" class="hint">
        The image and the storage size cannot be changed later. Storage is a limit: the device only
        takes the space it uses.
      </p>
      <p v-if="editing?.saved" class="hint">
        Android is saved as you left it. If you change more than the name, it starts from the beginning
        and apps lose what they have not saved.
      </p>
      <div class="buttons">
        <button type="button" @click="dialog.close()">Cancel</button>
        <button type="submit" class="primary" :disabled="saving || (!editing && storage.length === 0)">
          {{ editing ? "Save changes" : "Create device" }}
        </button>
      </div>
    </form>
  </dialog>
</template>

<style scoped>
dialog {
  width: min(480px, 90vw);
}

h1 {
  margin: 0 0 16px;
  font-size: 15px;
}

.field {
  display: grid;
  gap: 4px;
  margin-bottom: 14px;
}

label {
  font-weight: 550;
}

input,
select {
  width: 100%;

  &[aria-invalid="true"] {
    border-color: var(--danger);
  }
}

p {
  margin: 0;
}

.problem {
  color: var(--danger);
}

.hint {
  color: var(--text-muted);
}

.memory,
.storage {
  margin: -8px 0 14px;
}
</style>
