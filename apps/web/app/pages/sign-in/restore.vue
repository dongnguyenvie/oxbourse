<script setup lang="ts">
import View from '~/views/sign-in/restore/view.vue';
import { definePageMeta } from '#imports';

/**
 * ACC-62 / ACC-125 / WEB-30: "Restore your account?" with the purge date.
 * Restore signs in with the error's `restoreToken`; "Not now" goes back to
 * sign-in. Without a token (purge date passed) only the message is shown.
 */
definePageMeta({ layout: 'auth' });
</script>

<template>
  <View />
</template>
