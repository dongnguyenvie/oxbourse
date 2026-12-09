<script setup lang="ts">
import View from '~/views/admin/index/view.vue';
import { definePageMeta } from '#imports';

/** Admin home (admin.md Screens, MOD-92, MOD-39): open items per queue, the oldest item's age, my claims. */
definePageMeta({ layout: 'admin' });
</script>

<template>
  <View />
</template>
