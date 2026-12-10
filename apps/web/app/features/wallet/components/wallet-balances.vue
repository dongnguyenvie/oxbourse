<script setup lang="ts">
import { Card } from '~/shared/ui/card';
import type { WalletBalanceRow, WalletType } from '../wallet-types';
import MobileCardList from '~/shared/components/mobile-card-list.vue';

/**
 * XUI-6 / XUI-7 / XUI-30: balances grouped per wallet type, at the asset's display decimals.
 * Below `sm` each line is a two-line card row (asset left, available right with the amount in
 * orders under it); from `sm` up, a three-column table.
 */
defineProps<{ groups: { walletType: WalletType; rows: WalletBalanceRow[] }[] }>();
</script>

<template>
  <div class="grid items-start gap-4 md:grid-cols-2 2xl:grid-cols-4">
    <Card v-for="group in groups" :key="group.walletType" class="flex min-w-0 flex-col gap-3 p-4">
      <h2 class="text-base font-semibold">{{ $t(`wallet.types.${group.walletType}`) }}</h2>
      <p v-if="!group.rows.length" class="text-sm text-muted-foreground">{{ $t('wallet.noBalances') }}</p>
      <template v-else>
        <MobileCardList :items="group.rows" :item-key="(row) => row.assetId" data-testid="balance-cards">
          <template #default="{ item: row }">
            <div class="flex items-start justify-between gap-3">
              <span class="font-semibold">{{ row.code }}</span>
              <span class="flex min-w-0 flex-col items-end text-right">
                <span class="num text-sm font-semibold break-all">{{ row.available }}</span>
                <span v-if="row.lockedMinor !== '0'" class="text-xs text-muted-foreground">
                  {{ $t('wallet.locked') }} <span class="num">{{ row.locked }}</span>
                </span>
              </span>
            </div>
          </template>
        </MobileCardList>
        <table class="hidden w-full table-fixed text-sm sm:table" data-testid="balance-table">
          <thead>
            <tr class="text-left text-xs text-muted-foreground">
              <th class="w-1/5 pb-1 font-medium">{{ $t('wallet.asset') }}</th>
              <th class="pb-1 text-right font-medium">{{ $t('wallet.available') }}</th>
              <th class="pb-1 text-right font-medium">{{ $t('wallet.locked') }}</th>
            </tr>
          </thead>
          <tbody>
            <tr v-for="row in group.rows" :key="row.assetId" class="border-t border-border">
              <td class="py-2 font-medium">{{ row.code }}</td>
              <td class="py-2 text-right num break-all">{{ row.available }}</td>
              <td class="py-2 text-right num break-all text-muted-foreground">{{ row.locked }}</td>
            </tr>
          </tbody>
        </table>
      </template>
    </Card>
  </div>
</template>
