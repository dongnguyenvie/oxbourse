<script setup lang="ts">
import View from '~/views/admin/admins/view.vue';
import { definePageMeta } from '#imports';

/**
 * Admin accounts (admin.md Admin accounts, `admin:write`): list, invite,
 * change role, disable / enable, reset TOTP. Your own row has no controls
 * (ADM-16); `LAST_ADMIN` and `SELF_CHANGE` from the API are shown as errors.
 */
definePageMeta({ layout: 'admin' });
</script>

<template>
  <View />
</template>
