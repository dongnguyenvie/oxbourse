<script setup lang="ts">
import View from '~/views/admin/binary/view.vue';
import { definePageMeta } from '#imports';

/** Binary symbols, round browser and pool P&L (XAD-20, XAD-23..25, `metrics:read`; editing needs `exchange:binary_write`). */
definePageMeta({ layout: 'admin' });
</script>

<template>
  <View />
</template>
