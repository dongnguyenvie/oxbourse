<script setup lang="ts">
import { definePageMeta, useRoute } from '#imports';
import View from '~/views/admin/ledger/view.vue';

/** Ledger (trading-admin.md XAD-31, `exchange.ledger.read`): member balances and entries, reconciliation runs, four-eyes adjustments. */
definePageMeta({ layout: 'admin' });
const route = useRoute();
</script>

<template>
  <View :member="typeof route.query.member === 'string' ? route.query.member : undefined" />
</template>
