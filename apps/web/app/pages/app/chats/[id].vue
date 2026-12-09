<script setup lang="ts">
import View from '~/views/app/chats/[id]/view.vue';
import { definePageMeta, useRoute } from '#imports';

definePageMeta({ layout: 'app', fill: true });
const route = useRoute();
</script>

<template>
  <View :id="String(route.params.id)" />
</template>
