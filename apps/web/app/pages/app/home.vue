<script setup lang="ts">
import { definePageMeta } from '#imports';
import View from '~/views/app/home/view.vue';

/** Home (XUI-27): the demo screens and the market overview. */
definePageMeta({ layout: 'app', wide: true });
</script>

<template>
  <View />
</template>
