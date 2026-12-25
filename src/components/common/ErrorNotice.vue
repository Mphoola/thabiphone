<script setup>
defineProps({
  title: { type: String, required: true },
  error: { type: Object, required: true },
});
</script>

<template>
  <div class="notice" role="alert">
    <strong>{{ title }}</strong>
    <p>{{ error.message }}</p>
    <code>{{ error.code }}</code>
  </div>
</template>

<style scoped>
/* Also lies on the splash. */
.notice {
  position: relative;
  z-index: 1;
  margin-bottom: 20px;
  padding: 12px 16px;
  border: 1px solid var(--danger);
  border-radius: 12px;
  background: var(--raised);
}

strong {
  color: var(--danger);
}

p {
  margin: 4px 0;
}

code {
  color: var(--text-muted);
  font-size: 12px;
}
</style>
