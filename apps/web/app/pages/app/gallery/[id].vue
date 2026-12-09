<script setup lang="ts">
import View from '~/views/app/gallery/[id]/view.vue';
import { definePageMeta, useRoute } from '#imports';

/** Another member's gallery, with block and report. */
definePageMeta({ layout: 'app' });
const route = useRoute();
</script>

<template>
  <View :id="String(route.params.id)" />
</template>
