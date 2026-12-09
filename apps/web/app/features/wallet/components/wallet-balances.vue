<script setup lang="ts">
import { Card } from '~/shared/ui/card';
import type { WalletBalanceRow, WalletType } from '../wallet-types';

/** XUI-6 / XUI-7: balances grouped per wallet type; numbers are tabular, from decimal strings. */
defineProps<{ groups: { walletType: WalletType; rows: WalletBalanceRow[] }[] }>();
</script>

<template>
  <div class="grid gap-4 md:grid-cols-2">
    <Card v-for="group in groups" :key="group.walletType" class="flex flex-col gap-3 p-4">
      <h2 class="text-base font-semibold">{{ $t(`wallet.types.${group.walletType}`) }}</h2>
      <p v-if="!group.rows.length" class="text-sm text-muted-foreground">{{ $t('wallet.noBalances') }}</p>
      <table v-else class="w-full text-sm">
        <thead>
          <tr class="text-left text-xs text-muted-foreground">
            <th class="pb-1 font-medium">{{ $t('wallet.asset') }}</th>
            <th class="pb-1 text-right font-medium">{{ $t('wallet.available') }}</th>
            <th class="pb-1 text-right font-medium">{{ $t('wallet.locked') }}</th>
          </tr>
        </thead>
        <tbody>
          <tr v-for="row in group.rows" :key="row.assetId" class="border-t border-border">
            <td class="py-2 font-medium">{{ row.code }}</td>
            <td class="py-2 text-right font-mono tabular-nums">{{ row.available }}</td>
            <td class="py-2 text-right font-mono tabular-nums text-muted-foreground">{{ row.locked }}</td>
          </tr>
        </tbody>
      </table>
    </Card>
  </div>
</template>
