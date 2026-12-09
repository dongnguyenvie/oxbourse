<script setup lang="ts">
import { onMounted } from 'vue';
import { FlaskConical } from 'lucide-vue-next';
import { useFaucetStore } from '../faucet-store';

/** FCT-5: the demo banner, shown only while the deploy's faucet flag is on. */
const faucet = useFaucetStore();
onMounted(() => {
  if (!faucet.loaded) void faucet.refresh();
});
</script>

<template>
  <div
    v-if="faucet.enabled"
    role="status"
    class="flex items-center justify-center gap-2 border-b border-border bg-muted px-4 py-2 text-center text-sm text-foreground"
  >
    <FlaskConical class="size-4 shrink-0" aria-hidden="true" />
    <span>{{ $t('faucet.banner') }}</span>
  </div>
</template>
