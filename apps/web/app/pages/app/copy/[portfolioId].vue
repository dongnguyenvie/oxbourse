<script setup lang="ts">
import { definePageMeta, useRoute } from '#imports';
import View from '~/views/app/copy/[portfolioId]/view.vue';

/** Lead trader page (XUI-18, CPY-41, CPY-43). */
definePageMeta({ layout: 'app' });
const route = useRoute();
</script>

<template>
  <View :portfolio-id="String(route.params.portfolioId)" />
</template>
