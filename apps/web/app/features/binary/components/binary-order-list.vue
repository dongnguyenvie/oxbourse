<script setup lang="ts">
import { useFormat } from '~/shared/composables/use-format';
import { Badge } from '~/shared/ui/badge';
import { formatPrice, formatStake } from '../binary-format';
import type { BinaryOrderRow } from '../binary-types';

/** XUI-3: my stakes and their results, newest first (BIN-24). */
defineProps<{ orders: BinaryOrderRow[] }>();
const fmt = useFormat();

function tone(status: string) {
  if (status === 'won') return 'success';
  if (status === 'lost') return 'danger';
  if (status === 'open') return 'plum';
  return 'muted';
}
</script>

<template>
  <section class="flex flex-col gap-2 rounded-xl border border-border bg-card p-4">
    <h2 class="text-sm font-semibold">{{ $t('binary.orders.title') }}</h2>
    <p v-if="!orders.length" class="text-sm text-muted-foreground">{{ $t('binary.orders.empty') }}</p>
    <div v-else class="overflow-x-auto">
      <table class="w-full text-xs" data-testid="orders">
        <thead class="text-left text-muted-foreground">
          <tr>
            <th class="py-1 pr-3 font-medium">{{ $t('binary.orders.time') }}</th>
            <th class="py-1 pr-3 font-medium">{{ $t('binary.orders.symbol') }}</th>
            <th class="py-1 pr-3 font-medium">{{ $t('binary.orders.side') }}</th>
            <th class="py-1 pr-3 text-right font-medium">{{ $t('binary.orders.stake') }}</th>
            <th class="py-1 pr-3 text-right font-medium">{{ $t('binary.orders.prices') }}</th>
            <th class="py-1 pr-3 font-medium">{{ $t('binary.orders.status') }}</th>
            <th class="py-1 text-right font-medium">{{ $t('binary.orders.payout') }}</th>
          </tr>
        </thead>
        <tbody>
          <tr v-for="order in orders" :key="order.id" class="border-t border-border">
            <td class="py-1.5 pr-3 font-mono tabular-nums">{{ fmt.time(order.createdAt) }}</td>
            <td class="py-1.5 pr-3 font-mono">{{ order.symbol }}</td>
            <td
              class="py-1.5 pr-3 font-semibold"
              :class="order.side === 'UP' ? 'text-success' : 'text-destructive'"
            >
              {{ order.side === 'UP' ? '▲' : '▼' }}
              {{ $t(`binary.side.${order.side === 'UP' ? 'up' : 'down'}`) }}
            </td>
            <td class="py-1.5 pr-3 text-right font-mono tabular-nums">{{ formatStake(order.stake) }}</td>
            <td class="py-1.5 pr-3 text-right font-mono tabular-nums">
              {{ formatPrice(order.openPrice) }} → {{ formatPrice(order.closePrice) }}
            </td>
            <td class="py-1.5 pr-3">
              <Badge variant="soft" :tone="tone(order.status)">{{
                $t(`binary.orders.statuses.${order.status}`)
              }}</Badge>
            </td>
            <td class="py-1.5 text-right font-mono tabular-nums">
              {{ order.payout === null ? '–' : formatStake(order.payout) }}
            </td>
          </tr>
        </tbody>
      </table>
    </div>
  </section>
</template>
