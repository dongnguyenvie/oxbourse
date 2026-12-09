<script setup lang="ts">
import View from '~/views/admin/legal/view.vue';
import { definePageMeta } from '#imports';

/**
 * Legal documents (APP-8..11, ADM-31, `app_config:write`): the current
 * version per type and locale, and a Markdown editor with preview that
 * publishes a new version. Rows are never edited; publishing inserts one.
 */
definePageMeta({ layout: 'admin' });
</script>

<template>
  <View />
</template>
