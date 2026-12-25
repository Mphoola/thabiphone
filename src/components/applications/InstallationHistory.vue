<script setup>
import { formatVersion } from "./format.js";

defineProps({ events: { type: Array, required: true } });

const time = new Intl.DateTimeFormat(undefined, { dateStyle: "medium", timeStyle: "short" });
const date = (event) => new Date(event.time * 1000);
</script>

<template>
  <details v-if="events.length > 0">
    <summary>Installation history</summary>
    <ol>
      <li v-for="event in events" :key="event.id">
        <span>
          {{ event.action === "installed" ? "Installed" : "Uninstalled" }} {{ event.name
          }}<template v-if="event.version || event.versionCode">, {{ formatVersion(event) }}</template>
        </span>
        <time :datetime="date(event).toISOString()">{{ time.format(date(event)) }}</time>
      </li>
    </ol>
  </details>
</template>

<style scoped>
details {
  margin-top: 28px;
}

summary {
  font-weight: 550;
}

ol {
  margin: 8px 0 0;
  padding: 0;
  list-style: none;
}

li {
  display: flex;
  justify-content: space-between;
  gap: 16px;
  padding: 6px 0;
  overflow-wrap: anywhere;
}

time {
  flex: none;
  color: var(--text-muted);
}
</style>
