<script setup lang="ts">
import View from '~/views/admin/assets/view.vue';
import { definePageMeta } from '#imports';

/**
 * Assets and networks (XAD-12, WAL-4, `exchange:assets_write`): every asset with its networks;
 * add an asset or a network, edit limits, fee and confirmations, switch deposits, withdrawals
 * or the asset itself on and off.
 */
definePageMeta({ layout: 'admin' });
</script>

<template>
  <View />
</template>
