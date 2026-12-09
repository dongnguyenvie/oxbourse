<script setup lang="ts">
import { definePageMeta, useRoute } from '#imports';
import View from '~/views/app/trade/binary/[symbol]/view.vue';

/** XUI-3: the binary options screen of one index symbol. */
definePageMeta({ layout: 'app', wide: true });
const route = useRoute();
</script>

<template>
  <View :symbol="String(route.params.symbol)" />
</template>
