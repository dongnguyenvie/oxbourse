<script setup lang="ts">
import type { Withdrawal } from '~/core/api/__generated__/member/models';
import type { ApiFailure } from '~/core/api/api-errors';
import { useErrorMessage } from '~/core/api/composables/use-error-message';
import InlineError from '~/shared/components/inline-error.vue';
import LoadError from '~/shared/components/load-error.vue';
import { Skeleton } from '~/shared/ui/skeleton';
import { Badge } from '~/shared/ui/badge';
import { Button } from '~/shared/ui/button';
import { Card } from '~/shared/ui/card';
import { useFormat } from '~/shared/composables/use-format';
import { formatAssetAmount } from '~/shared/utils/format-amount';
import MobileCardList from '~/shared/components/mobile-card-list.vue';

/**
 * XUI-6: the member's withdrawals, newest first; amounts from minor-unit strings at the asset
 * display decimals (XUI-7, XUI-30); below `sm` each withdrawal is a card, from `sm` up a table row. Loading and a failed read have their own states; a failed next page keeps the
 * rows (XUI-25, ENG-100).
 */
defineProps<{
  items: Withdrawal[];
  hasMore: boolean;
  loading: boolean;
  loaded: boolean;
  failure: ApiFailure | null;
}>();
defineEmits<{ more: []; retry: [] }>();
const walletError = useErrorMessage('wallet');
const fmt = useFormat();

const amountOf = (w: Withdrawal) => formatAssetAmount(w.amount, w.scale, w.asset);
const short = (hash: string) => `${hash.slice(0, 8)}…${hash.slice(-6)}`;
</script>

<template>
  <Card class="flex flex-col gap-3 p-4">
    <h2 class="text-base font-semibold">{{ $t('wallet.history.title') }}</h2>
    <LoadError v-if="!loaded && failure" :message="walletError(failure)" @retry="$emit('retry')" />
    <Skeleton v-else-if="!loaded" class="h-24 rounded-xl" />
    <p v-else-if="!items.length" class="text-sm text-muted-foreground">{{ $t('wallet.history.empty') }}</p>
    <MobileCardList v-else :items="items" :item-key="(w) => w.id" data-testid="withdrawal-cards">
      <template #default="{ item: w }">
        <div class="flex items-baseline justify-between gap-3">
          <span class="font-semibold">
            <span class="num">{{ amountOf(w) }}</span> {{ w.asset }}
          </span>
          <Badge variant="outline">{{ $t(`wallet.history.statuses.${w.status}`) }}</Badge>
        </div>
        <div class="flex flex-wrap items-baseline justify-between gap-x-3 text-xs text-muted-foreground">
          <span>{{ fmt.dateTime(w.createdAt) }}</span>
          <span class="font-mono">{{ $t('wallet.history.to') }} {{ short(w.address) }}</span>
        </div>
        <p v-if="w.status === 'REQUESTED' && w.reviewRequired" class="text-xs text-muted-foreground">
          {{ $t('wallet.history.inReview') }}
        </p>
        <p v-if="w.txHash" class="font-mono text-xs text-muted-foreground">{{ short(w.txHash) }}</p>
      </template>
    </MobileCardList>
    <div v-if="loaded && items.length" class="hidden overflow-x-auto sm:block">
      <table class="w-full text-sm" data-testid="withdrawal-table">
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
            <td class="py-2 text-right num">{{ amountOf(w) }}</td>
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
    <InlineError
      v-if="loaded && failure"
      :failure="failure"
      @retry="hasMore ? $emit('more') : $emit('retry')"
    />
    <Button v-if="hasMore" type="button" variant="outline" :disabled="loading" @click="$emit('more')">
      {{ $t('wallet.history.more') }}
    </Button>
  </Card>
</template>
