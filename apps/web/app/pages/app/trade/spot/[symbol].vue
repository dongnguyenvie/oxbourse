<script setup lang="ts">
import { definePageMeta, useRoute } from '#imports';
import View from '~/views/app/trade/spot/[symbol]/view.vue';

/** Spot trading (TODO: spec reference). */
definePageMeta({ layout: 'app' });
const route = useRoute();
</script>

<template>
  <View :symbol="String(route.params.symbol)" />
</template>
