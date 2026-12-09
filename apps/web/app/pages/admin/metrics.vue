<script setup lang="ts">
import View from '~/views/admin/metrics/view.vue';
import { definePageMeta } from '#imports';

/** Metrics dashboard (ADM-40..48, `metrics:read`): KPI tiles with change vs previous period, a chart per metric, CSV. */
definePageMeta({ layout: 'admin' });
</script>

<template>
  <View />
</template>
