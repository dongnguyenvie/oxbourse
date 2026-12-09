<script setup lang="ts">
import View from '~/views/admin/support/view.vue';
import { definePageMeta } from '#imports';

/** Support inbox (APP-19, APP-20, ADM-32, `support:read`): safety first, then longest waiting; status and category filters. */
definePageMeta({ layout: 'admin' });
</script>

<template>
  <View />
</template>
