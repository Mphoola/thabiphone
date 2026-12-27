<script setup>
defineProps({ title: { type: String, required: true } });
</script>

<template>
  <section class="empty">
    <h2>{{ title }}</h2>
    <div class="text"><slot /></div>
  </section>
</template>

<style scoped>
.empty {
  padding: 40px 24px;
  border: 1px solid var(--border);
  border-radius: 12px;
  background: var(--raised);
  box-shadow: var(--shadow);
  text-align: center;
}

h2 {
  margin: 0 0 6px;
  font-size: 15px;
}

.text {
  max-width: 46ch;
  margin: 0 auto;
  color: var(--text-muted);
}
</style>
