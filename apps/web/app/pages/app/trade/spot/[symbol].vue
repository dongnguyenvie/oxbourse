<script setup lang="ts">
import { definePageMeta, useRoute } from '#imports';
import View from '~/views/app/trade/spot/[symbol]/view.vue';

/** Spot trading (XUI-4, XUI-10). */
definePageMeta({ layout: 'app', fill: true });
const route = useRoute();
</script>

<template>
  <View :symbol="String(route.params.symbol)" />
</template>
