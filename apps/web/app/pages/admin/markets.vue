<script setup lang="ts">
import { definePageMeta } from '#imports';
import View from '~/views/admin/markets/view.vue';

/** Markets (TODO: spec reference). */
definePageMeta({ layout: 'admin' });
</script>

<template>
  <View />
</template>
