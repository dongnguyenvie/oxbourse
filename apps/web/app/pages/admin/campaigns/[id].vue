<script setup lang="ts">
import View from '~/views/admin/campaigns/[id]/view.vue';
import { definePageMeta, useRoute } from '#imports';

/**
 * Campaign editor (admin.md ADM-34, notifications.md MKT-7..13). `new` creates a draft.
 * Preview, test send and schedule work on the saved draft, so they save pending edits first.
 * Scheduled campaigns can be cancelled (back to draft); sending / sent ones are read-only.
 */
definePageMeta({ layout: 'admin' });
const route = useRoute();
</script>

<template>
  <View :id="String(route.params.id)" />
</template>
