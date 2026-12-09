<script setup lang="ts">
import View from '~/views/appeal/view.vue';
import { definePageMeta } from '#imports';

/**
 * MOD-89: sign-in was refused with `ACCOUNT_BANNED` or `ACCOUNT_SUSPENDED`.
 * Shows the reason, the Community Guidelines and, by `appealStatus`, the
 * appeal form or where the appeal stands. The state lives in memory only;
 * opened directly it asks the member to sign in first.
 */
definePageMeta({ layout: 'auth' });
</script>

<template>
  <View />
</template>
