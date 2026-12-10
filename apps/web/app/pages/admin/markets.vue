<script setup lang="ts">
import { definePageMeta } from '#imports';
import View from '~/views/admin/markets/view.vue';

/** Spot markets and the market-maker bot (XAD-21, XAD-22). */
definePageMeta({ layout: 'admin' });
</script>

<template>
  <View />
</template>
