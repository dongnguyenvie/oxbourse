<script setup lang="ts">
import View from '~/views/admin/users/[id]/view.vue';
import { definePageMeta, useRoute } from '#imports';

/** User detail (admin.md Screens). */
definePageMeta({ layout: 'admin' });
const route = useRoute();
</script>

<template>
  <View :id="String(route.params.id)" />
</template>
