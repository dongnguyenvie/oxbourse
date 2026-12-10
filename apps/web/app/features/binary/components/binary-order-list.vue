<script setup lang="ts">
import { BinaryOrderStatus } from '@repo/core';
import { useFormat } from '~/shared/composables/use-format';
import LoadError from '~/shared/components/load-error.vue';
import { Skeleton } from '~/shared/ui/skeleton';
import { Badge } from '~/shared/ui/badge';
import { formatPrice, formatStake } from '../binary-format';
import type { BinaryOrderRow } from '../binary-types';

/** XUI-3: my stakes and their results, newest first (BIN-24), with the read's states (XUI-26). */
defineProps<{ orders: BinaryOrderRow[]; loading: boolean; failure: string }>();
defineEmits<{ retry: [] }>();
const fmt = useFormat();

function tone(status: string) {
  if (status === BinaryOrderStatus.WON) return 'success';
  if (status === BinaryOrderStatus.LOST) return 'danger';
  if (status === BinaryOrderStatus.OPEN) return 'plum';
  return 'muted';
}
</script>

<template>
  <section class="flex flex-col gap-2 rounded-xl border border-border bg-card p-4">
    <h2 class="text-sm font-semibold">{{ $t('binary.orders.title') }}</h2>
    <LoadError v-if="failure" :message="failure" @retry="$emit('retry')" />
    <Skeleton v-else-if="loading && !orders.length" class="h-16" />
    <p v-else-if="!orders.length" class="text-sm text-muted-foreground">{{ $t('binary.orders.empty') }}</p>
    <div v-if="orders.length" class="overflow-x-auto">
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
