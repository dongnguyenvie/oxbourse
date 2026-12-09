<script setup lang="ts">
import View from '~/views/admin/audit/view.vue';
import { definePageMeta, useRoute } from '#imports';

/** Audit log (admin.md Audit log, `audit:read`): filter by actor, target, action and date range; a row opens its before / after. */
definePageMeta({ layout: 'admin' });
const route = useRoute();
</script>

<template>
  <View
    :target="typeof route.query.target === 'string' ? route.query.target : undefined"
    :actor="typeof route.query.actor === 'string' ? route.query.actor : undefined"
  />
</template>
