<script setup lang="ts">
import { BinaryRoundStatus } from '@repo/core';
import { useFormat } from '~/shared/composables/use-format';
import { Badge } from '~/shared/ui/badge';
import { formatPrice } from '../binary-format';
import type { BinaryRoundRow } from '../binary-types';

/** XUI-3: the finished rounds of the symbol, newest first: prices and the result. */
defineProps<{ rounds: BinaryRoundRow[] }>();
const fmt = useFormat();

/** `up`, `down`, `tie` or `void`, from the two prices as decimal strings (BIN-12). */
function result(round: BinaryRoundRow): 'up' | 'down' | 'tie' | 'void' {
  if (round.status === BinaryRoundStatus.VOID || !round.openPrice || !round.closePrice) return 'void';
  const [a = '0', b = '0'] = [round.openPrice, round.closePrice];
  const scale = Math.max(a.split('.')[1]?.length ?? 0, b.split('.')[1]?.length ?? 0);
  const digits = (p: string) =>
    BigInt(p.replace('.', '') + '0'.repeat(scale - (p.split('.')[1]?.length ?? 0)));
  const open = digits(a);
  const close = digits(b);
  return close > open ? 'up' : close < open ? 'down' : 'tie';
}
</script>

<template>
  <section class="flex flex-col gap-2 rounded-xl border border-border bg-card p-4">
    <h2 class="text-sm font-semibold">{{ $t('binary.history.title') }}</h2>
    <p v-if="!rounds.length" class="text-sm text-muted-foreground">{{ $t('binary.history.empty') }}</p>
    <ul v-else class="flex flex-col divide-y divide-border text-xs" data-testid="round-history">
      <li
        v-for="round in rounds.slice(0, 10)"
        :key="round.id"
        class="flex items-center justify-between gap-2 py-1.5"
      >
        <span class="num w-16 shrink-0 text-muted-foreground">{{ fmt.time(round.locksAt) }}</span>
        <span class="num min-w-0 flex-1 text-right"
          >{{ formatPrice(round.openPrice) }} → {{ formatPrice(round.closePrice) }}</span
        >
        <Badge
          class="w-20 shrink-0 justify-center"
          variant="soft"
          :tone="result(round) === 'up' ? 'success' : result(round) === 'down' ? 'danger' : 'muted'"
        >
          {{ result(round) === 'up' ? '▲ ' : result(round) === 'down' ? '▼ ' : ''
          }}{{ $t(`binary.history.results.${result(round)}`) }}
        </Badge>
      </li>
    </ul>
  </section>
</template>
