<script setup lang="ts">
import View from '~/views/app/settings/data/view.vue';
import { definePageMeta } from '#imports';

/** Settings → Download my data (ACC-145); the "your data is ready" email links here (ACC-142). */
definePageMeta({ layout: 'app' });
</script>

<template>
  <View />
</template>
