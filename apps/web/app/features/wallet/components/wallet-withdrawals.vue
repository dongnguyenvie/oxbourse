<script setup lang="ts">
import type { Withdrawal } from '~/core/api/__generated__/member/models';
import { toDisplay } from '@repo/core';
import { Badge } from '~/shared/ui/badge';
import { Button } from '~/shared/ui/button';
import { Card } from '~/shared/ui/card';
import { useFormat } from '~/shared/composables/use-format';

/** XUI-6: the member's withdrawals, newest first; amounts from minor-unit strings at the asset scale (XUI-7). */
defineProps<{ items: Withdrawal[]; hasMore: boolean; loading: boolean }>();
defineEmits<{ more: [] }>();
const fmt = useFormat();

const amountOf = (w: Withdrawal) => toDisplay(BigInt(w.amount), w.scale);
const short = (hash: string) => `${hash.slice(0, 8)}…${hash.slice(-6)}`;
</script>

<template>
  <Card class="flex flex-col gap-3 p-4">
    <h2 class="text-base font-semibold">{{ $t('wallet.history.title') }}</h2>
    <p v-if="!items.length" class="text-sm text-muted-foreground">{{ $t('wallet.history.empty') }}</p>
    <div v-else class="overflow-x-auto">
      <table class="w-full text-sm">
        <thead>
          <tr class="text-left text-xs text-muted-foreground">
            <th class="pb-1 font-medium">{{ $t('wallet.history.time') }}</th>
            <th class="pb-1 font-medium">{{ $t('wallet.asset') }}</th>
            <th class="pb-1 text-right font-medium">{{ $t('wallet.transfer.amount') }}</th>
            <th class="pb-1 font-medium">{{ $t('wallet.history.to') }}</th>
            <th class="pb-1 font-medium">{{ $t('wallet.history.status') }}</th>
          </tr>
        </thead>
        <tbody>
          <tr v-for="w in items" :key="w.id" class="border-t border-border">
            <td class="py-2 whitespace-nowrap">{{ fmt.dateTime(w.createdAt) }}</td>
            <td class="py-2 font-medium">{{ w.asset }}</td>
            <td class="py-2 text-right font-mono tabular-nums">{{ amountOf(w) }}</td>
            <td class="py-2 font-mono text-xs">{{ short(w.address) }}</td>
            <td class="py-2">
              <Badge variant="outline">{{ $t(`wallet.history.statuses.${w.status}`) }}</Badge>
              <span
                v-if="w.status === 'REQUESTED' && w.reviewRequired"
                class="ml-2 text-xs text-muted-foreground"
              >
                {{ $t('wallet.history.inReview') }}
              </span>
              <span v-if="w.txHash" class="ml-2 font-mono text-xs text-muted-foreground">{{
                short(w.txHash)
              }}</span>
            </td>
          </tr>
        </tbody>
      </table>
    </div>
    <Button v-if="hasMore" type="button" variant="outline" :disabled="loading" @click="$emit('more')">
      {{ $t('wallet.history.more') }}
    </Button>
  </Card>
</template>
