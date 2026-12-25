<script setup>
import { ref, useId } from "vue";

import * as backend from "../../services/backend.js";
import ErrorNotice from "../common/ErrorNotice.vue";

const props = defineProps({
  deviceId: { type: String, required: true },
  ports: { type: Array, required: true },
});
const emit = defineEmits(["changed"]);

const id = useId();
const direction = ref("toAndroid");
const computer = ref("");
const android = ref("");
const error = ref(null);
const busy = ref(false);

const describe = (port) =>
  port.direction === "toAndroid"
    ? `localhost:${port.computer} on this computer reaches port ${port.android} in Android`
    : `localhost:${port.android} in Android reaches port ${port.computer} on this computer`;

async function change(action) {
  busy.value = true;
  try {
    emit("changed", await action());
    error.value = null;
    return true;
  } catch (caught) {
    error.value = caught;
    return false;
  } finally {
    busy.value = false;
  }
}

async function add() {
  const port = { direction: direction.value, computer: computer.value, android: android.value };
  if (await change(() => backend.addPort(props.deviceId, port))) {
    computer.value = "";
    android.value = "";
  }
}
</script>

<template>
  <h3>Ports</h3>
  <p>For developers: connect a server in Android or on this computer to the other side. A connection lasts until the device stops.</p>
  <ErrorNotice v-if="error" title="The ports were not changed" :error="error" />
  <ul v-if="ports.length > 0" aria-label="Connected ports">
    <li v-for="port in ports" :key="`${port.direction}-${port.computer}-${port.android}`">
      <span>{{ describe(port) }}</span>
      <button
        :disabled="busy"
        :aria-label="`Remove: ${describe(port)}`"
        @click="change(() => backend.removePort(deviceId, port))"
      >
        Remove
      </button>
    </li>
  </ul>
  <form @submit.prevent.stop="add">
    <div class="field">
      <label :for="`${id}-direction`">The server runs</label>
      <select :id="`${id}-direction`" v-model="direction" name="direction">
        <option value="toAndroid">in Android</option>
        <option value="toComputer">on this computer</option>
      </select>
    </div>
    <div class="field">
      <label :for="`${id}-computer`">Computer port</label>
      <input
        :id="`${id}-computer`"
        v-model.number="computer"
        name="computer"
        type="number"
        min="1"
        max="65535"
        required
      />
    </div>
    <div class="field">
      <label :for="`${id}-android`">Android port</label>
      <input
        :id="`${id}-android`"
        v-model.number="android"
        name="android"
        type="number"
        min="1"
        max="65535"
        required
      />
    </div>
    <button type="submit" :disabled="busy">Connect</button>
  </form>
</template>

<style scoped>
h3 {
  margin: 20px 0 4px;
  font-size: 13px;
}

p {
  margin: 0 0 10px;
  color: var(--text-muted);
}

ul {
  margin: 0 0 10px;
  padding: 0;
  list-style: none;
}

li {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 14px;
  padding: 6px 0;
  border-bottom: 1px solid var(--border);
}

form {
  display: flex;
  align-items: end;
  gap: 10px;
}

.field {
  display: grid;
  gap: 4px;
}

input,
select {
  width: 130px;
}
</style>
