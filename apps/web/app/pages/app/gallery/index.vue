<script setup lang="ts">
import { definePageMeta } from '#imports';
import View from '~/views/app/gallery/index/view.vue';

/** My photos (upload, reorder, delete) and the members list. */
definePageMeta({ layout: 'app' });
</script>

<template>
  <View />
</template>
