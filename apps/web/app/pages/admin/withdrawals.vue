<script setup lang="ts">
import View from '~/views/admin/withdrawals/view.vue';
import { definePageMeta } from '#imports';

/**
 * Withdrawals queue (XAD-30, WAL-21): requests waiting for review, approve or reject; above the
 * dual threshold a second staff member approves (four-eyes).
 */
definePageMeta({ layout: 'admin' });
</script>

<template>
  <View />
</template>
