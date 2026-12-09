<script setup lang="ts">
import View from '~/views/unsubscribe/view.vue';
import { definePageMeta, useRoute } from '#imports';

/**
 * Marketing email opt-out from the footer link (notifications.md MKT-15): no sign-in, the signed
 * token is the proof. A button confirms, so mail scanners that open links do not unsubscribe anyone.
 */
definePageMeta({ layout: 'default' });
const route = useRoute();
</script>

<template>
  <View :token="String(route.query.token ?? '')" />
</template>
