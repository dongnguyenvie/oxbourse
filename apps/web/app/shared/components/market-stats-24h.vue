<script setup lang="ts">
import { computed } from 'vue';
import { DIRECTION_CLASS, formatChangePct } from '~/shared/utils/change-pct';
import { formatDecimal } from '~/shared/utils/format-amount';

/**
 * XUI-29: the last 24 hours beside a trade screen's last price: change in the up / down colour,
 * high, low and volume in the base asset; `—` for a market that did not trade.
 */
const props = defineProps<{
  stats: { priceChangePct: string; high: string; low: string; volume: string } | null;
  base: string;
}>();

const change = computed(() => formatChangePct(props.stats?.priceChangePct ?? null));
const items = computed(() => [
  // XUI-30: grouped thousands, so a phone reads 64,126.36 at a glance.
  { key: 'high', value: props.stats ? formatDecimal(props.stats.high) : null },
  { key: 'low', value: props.stats ? formatDecimal(props.stats.low) : null },
  { key: 'volume', value: props.stats ? `${formatDecimal(props.stats.volume)} ${props.base}` : null },
]);
</script>

<template>
  <dl class="flex flex-wrap items-center gap-x-6 gap-y-1" data-testid="market-stats-24h">
    <div class="flex flex-col-reverse">
      <dt class="text-2xs text-muted-foreground">{{ $t('common.stats24h.change') }}</dt>
      <dd
        class="num text-13 font-medium"
        :class="change ? DIRECTION_CLASS[change.direction] : 'text-muted-foreground'"
      >
        {{ change?.label ?? '—' }}
      </dd>
    </div>
    <div v-for="item in items" :key="item.key" class="flex flex-col-reverse">
      <dt class="text-2xs text-muted-foreground">{{ $t(`common.stats24h.${item.key}`) }}</dt>
      <dd class="num text-13 font-medium">{{ item.value ?? '—' }}</dd>
    </div>
  </dl>
</template>
