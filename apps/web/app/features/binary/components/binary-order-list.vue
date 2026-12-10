<script setup lang="ts">
import { BinaryOrderStatus } from '@repo/core';
import { useI18n } from '#imports';
import { useFormat } from '~/shared/composables/use-format';
import LoadError from '~/shared/components/load-error.vue';
import { Skeleton } from '~/shared/ui/skeleton';
import { Badge } from '~/shared/ui/badge';
import { formatPrice, formatStake } from '../binary-format';
import type { BinaryOrderRow } from '../binary-types';
import MobileCardList from '~/shared/components/mobile-card-list.vue';

/**
 * XUI-3: my stakes and their results, newest first (BIN-24), with the read's states (XUI-26).
 * XUI-30: below `sm` each stake is a card (side and market, result, stake, prices, payout);
 * from `sm` up a table whose cells never wrap. A stake whose round has not locked or closed
 * says so instead of a `–` placeholder.
 */
defineProps<{ orders: BinaryOrderRow[]; loading: boolean; failure: string }>();
defineEmits<{ retry: [] }>();
const fmt = useFormat();
const { t } = useI18n();

/** `open → close`, or the stage the round is in while a price is still to come. */
function pricesText(order: BinaryOrderRow) {
  if (!order.openPrice) return t('binary.orders.awaitingOpen');
  if (!order.closePrice) return `${formatPrice(order.openPrice)} → ${t('binary.orders.awaitingClose')}`;
  return `${formatPrice(order.openPrice)} → ${formatPrice(order.closePrice)}`;
}

function tone(status: string) {
  if (status === BinaryOrderStatus.WON) return 'success';
  if (status === BinaryOrderStatus.LOST) return 'danger';
  if (status === BinaryOrderStatus.OPEN) return 'accent';
  return 'muted';
}
</script>

<template>
  <section class="flex flex-col gap-2 rounded-xl border border-border bg-card p-4">
    <h2 class="text-sm font-semibold">{{ $t('binary.orders.title') }}</h2>
    <LoadError v-if="failure" :message="failure" @retry="$emit('retry')" />
    <Skeleton v-else-if="loading && !orders.length" class="h-16" />
    <p v-else-if="!orders.length" class="text-sm text-muted-foreground">{{ $t('binary.orders.empty') }}</p>
    <MobileCardList
      class="text-xs"
      v-if="orders.length"
      :items="orders"
      :item-key="(order) => order.id"
      data-testid="order-cards"
    >
      <template #default="{ item: order }">
        <div class="flex items-center justify-between gap-2">
          <span class="flex min-w-0 items-center gap-2">
            <span
              class="shrink-0 font-semibold"
              :class="order.side === 'UP' ? 'text-success' : 'text-destructive'"
            >
              {{ order.side === 'UP' ? '▲' : '▼' }}
              {{ $t(`binary.side.${order.side === 'UP' ? 'up' : 'down'}`) }}
            </span>
            <span class="truncate font-mono text-muted-foreground">{{ order.symbol }}</span>
          </span>
          <Badge variant="soft" :tone="tone(order.status)" class="shrink-0">{{
            $t(`binary.orders.statuses.${order.status}`)
          }}</Badge>
        </div>
        <div class="flex items-baseline justify-between gap-2">
          <span>
            <span class="text-muted-foreground">{{ $t('binary.orders.stake') }}</span>
            <span class="num ml-1 font-semibold">{{ formatStake(order.stake) }}</span>
          </span>
          <span v-if="order.payout !== null">
            <span class="text-muted-foreground">{{ $t('binary.orders.payout') }}</span>
            <span class="num ml-1 font-semibold">{{ formatStake(order.payout) }}</span>
          </span>
        </div>
        <div class="flex items-baseline justify-between gap-2 text-muted-foreground">
          <span class="num">{{ pricesText(order) }}</span>
          <span class="num shrink-0">{{ fmt.time(order.createdAt) }}</span>
        </div>
      </template>
    </MobileCardList>
    <div v-if="orders.length" class="hidden overflow-x-auto sm:block">
      <table class="w-full text-xs whitespace-nowrap" data-testid="orders">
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
            <td class="py-1.5 pr-3 num">{{ fmt.time(order.createdAt) }}</td>
            <td class="py-1.5 pr-3 font-mono">{{ order.symbol }}</td>
            <td
              class="py-1.5 pr-3 font-semibold"
              :class="order.side === 'UP' ? 'text-success' : 'text-destructive'"
            >
              {{ order.side === 'UP' ? '▲' : '▼' }}
              {{ $t(`binary.side.${order.side === 'UP' ? 'up' : 'down'}`) }}
            </td>
            <td class="py-1.5 pr-3 text-right num">{{ formatStake(order.stake) }}</td>
            <td class="py-1.5 pr-3 text-right num">{{ pricesText(order) }}</td>
            <td class="py-1.5 pr-3">
              <Badge variant="soft" :tone="tone(order.status)">{{
                $t(`binary.orders.statuses.${order.status}`)
              }}</Badge>
            </td>
            <td class="py-1.5 text-right num">
              {{ order.payout === null ? '–' : formatStake(order.payout) }}
            </td>
          </tr>
        </tbody>
      </table>
    </div>
  </section>
</template>
