<script setup lang="ts">
import View from '~/views/sign-in/consent/view.vue';
import { definePageMeta, useRoute } from '#imports';

/** ACC-27: an existing member accepts new Terms / Privacy versions before anything else. */
definePageMeta({ layout: 'auth' });
const route = useRoute();
</script>

<template>
  <View :redirect="route.query.redirect" />
</template>
