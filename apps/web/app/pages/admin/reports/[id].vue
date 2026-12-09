<script setup lang="ts">
import View from '~/views/admin/reports/[id]/view.vue';
import { definePageMeta, useRoute } from '#imports';

/**
 * Report case (admin.md Screens, MOD-14, ADM-28): reporter and target, reasons,
 * details, every open report on the target, the evidence; Dismiss or Take
 * action. The report is claimed while open (MOD-12); Next moves to the next
 * open report in queue order.
 */
definePageMeta({ layout: 'admin' });
const route = useRoute();
</script>

<template>
  <View :id="String(route.params.id)" />
</template>
