<script setup lang="ts">
import View from '~/views/admin/account/view.vue';
import { definePageMeta } from '#imports';

/**
 * Your admin account: who you are and a password change. An invited admin
 * with `mustChangePassword` is held here by the guard until they change it;
 * other sessions of this admin end, this one stays (ADM-15).
 */
definePageMeta({ layout: 'admin' });
</script>

<template>
  <View />
</template>
