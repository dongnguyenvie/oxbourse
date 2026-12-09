<script setup lang="ts">
import View from '~/views/admin/users/index/view.vue';
import { definePageMeta } from '#imports';

/** Member search (ADM-8..10): id, email, first name, Google/Apple subject or report id; status, tier and flag filters. */
definePageMeta({ layout: 'admin' });
</script>

<template>
  <View />
</template>
