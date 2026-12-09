<script setup lang="ts">
import View from '~/views/admin/flags/view.vue';
import { definePageMeta } from '#imports';

/**
 * Flags queue (admin.md Screens, MOD-39, ADM-33): unresolved automatic flags,
 * urgent first, filtered by type in the URL. Dismiss closes one flag (and lifts
 * an auto-hide); sanctions happen on the member's page.
 */
definePageMeta({ layout: 'admin' });
</script>

<template>
  <View />
</template>
