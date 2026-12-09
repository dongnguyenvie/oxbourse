<script setup lang="ts">
import View from '~/views/app/settings/index/view.vue';
import { definePageMeta } from '#imports';

/**
 * Settings: links on the left, language and account on the
 * right from `lg` up; one column on phones.
 */
definePageMeta({ layout: 'app', wide: true });
</script>

<template>
  <View />
</template>
