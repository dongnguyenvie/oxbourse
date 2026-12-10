<script setup lang="ts">
import { definePageMeta, useRoute } from '#imports';
import View from '~/views/app/trade/futures/[symbol]/view.vue';

/** Futures trading (XUI-5, XUI-15). */
definePageMeta({ layout: 'app', fill: true });
const route = useRoute();
</script>

<template>
  <View :symbol="String(route.params.symbol)" />
</template>
