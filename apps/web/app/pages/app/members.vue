<script setup lang="ts">
import { definePageMeta } from '#imports';
import View from '~/views/app/members/view.vue';

/** The member directory (BP-1.3 members, chats). */
definePageMeta({ layout: 'app' });
</script>

<template>
  <View />
</template>
