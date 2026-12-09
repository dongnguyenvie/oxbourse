<script setup lang="ts">
import View from '~/views/onboarding/index/view.vue';
import { definePageMeta } from '#imports';

/** ACC-180: the name step, then onboarding is complete. */
definePageMeta({ layout: 'auth' });
</script>

<template>
  <View />
</template>
