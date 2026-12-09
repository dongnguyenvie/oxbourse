<script setup lang="ts">
import View from '~/views/admin/reports/index/view.vue';
import { definePageMeta } from '#imports';

/**
 * Report queue (admin.md Screens, MOD-31, ADM-28): the API's order (auto-hidden
 * targets first), status tabs with counts, a reason filter. The filters live in
 * the URL so the report page's Next keeps them.
 */
definePageMeta({ layout: 'admin' });
</script>

<template>
  <View />
</template>
