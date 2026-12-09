<script setup lang="ts">
import View from '~/views/admin/sign-in/view.vue';
import { definePageMeta, useRoute } from '#imports';

/**
 * Admin sign-in (ACC-81, ACC-82): email + password, then an authenticator or
 * recovery code. The first sign-in enrols the authenticator from the
 * otpauth QR and shows the recovery codes once.
 */
definePageMeta({ layout: false });
const route = useRoute();
</script>

<template>
  <View :redirect="typeof route.query.redirect === 'string' ? route.query.redirect : undefined" />
</template>
