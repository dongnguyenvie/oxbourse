<script setup lang="ts">
import View from '~/views/admin/index/view.vue';
import { definePageMeta } from '#imports';

/** Admin home (admin.md Screens): the open support tickets and the console's entry points. */
definePageMeta({ layout: 'admin' });
</script>

<template>
  <View />
</template>
