<script setup lang="ts">
import { definePageMeta } from '#imports';
import View from '~/views/admin/faucet/view.vue';

/** Demo faucet (FCT-20..22): stats, the pause switch and a staff grant, for `exchange:faucet_grant`. */
definePageMeta({ layout: 'admin' });
</script>

<template>
  <View />
</template>
