<script setup lang="ts">
import View from '~/views/admin/campaigns/index/view.vue';
import { definePageMeta } from '#imports';

/** Campaign list (admin.md ADM-34, notifications.md MKT-7..19): newest first with state and counts. */
definePageMeta({ layout: 'admin' });
</script>

<template>
  <View />
</template>
