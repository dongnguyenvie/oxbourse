<script setup lang="ts">
import View from '~/views/admin/settings/view.vue';
import { definePageMeta } from '#imports';

/**
 * App config (APP-21..28, ADM-30, `app_config:write`): min / latest version
 * and store URL per platform, maintenance switch with EN / VI messages and an
 * end time. Turning maintenance on or raising a minimum asks first.
 */
definePageMeta({ layout: 'admin' });
</script>

<template>
  <View />
</template>
