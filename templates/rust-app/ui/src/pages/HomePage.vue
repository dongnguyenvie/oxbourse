<script setup lang="ts">
import { onMounted, ref } from 'vue';
import { getHealth, type Health } from '../api/health';
import StatusBadge from '../components/StatusBadge.vue';

const health = ref<Health | null>(null);
const error = ref<string | null>(null);

onMounted(async () => {
  try {
    health.value = await getHealth();
  } catch (e) {
    error.value = String(e);
  }
});
</script>

<template>
  <h1 class="mb-4 text-2xl font-bold">App</h1>
  <StatusBadge v-if="health" :ok="true" :label="`API ${health.status} v${health.version}`" />
  <StatusBadge v-else-if="error" :ok="false" :label="error" />
  <p v-else class="text-slate-500">Checking API…</p>
</template>
