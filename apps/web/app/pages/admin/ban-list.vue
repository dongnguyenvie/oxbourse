<script setup lang="ts">
import View from '~/views/admin/ban-list/view.vue';
import { definePageMeta } from '#imports';

/**
 * Ban list (admin.md Screens, moderation.md MOD-21..23, `ban_list:read`): hash prefix, type,
 * reason, acting admin and date, newest first. Add by raw value and remove with a note need
 * `ban_list:write`; the raw value is hashed by the API and never shown again.
 */
definePageMeta({ layout: 'admin' });
</script>

<template>
  <View />
</template>
