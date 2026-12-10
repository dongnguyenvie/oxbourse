<script setup lang="ts">
import { computed, onMounted, ref } from 'vue';
import { useHead, useI18n } from '#imports';
import LoadError from '~/shared/components/load-error.vue';
import { Button } from '~/shared/ui/button';
import { Skeleton } from '~/shared/ui/skeleton';
import { useErrorMessage } from '~/core/api/composables/use-error-message';
import { useRealtimeEvent } from '~/core/api/realtime';
import { ArrowDownToLine, ArrowLeftRight, ArrowUpFromLine, Droplets } from 'lucide-vue-next';
import { FaucetTopupDialog, useFaucetStore } from '~/features/faucet';
import { useSpotMarkets } from '~/features/spot-trade';
import { estimateValue, formatAssetAmount } from '~/shared/utils/format-amount';
import {
  WalletAddressBook,
  WalletBalances,
  WalletDepositDialog,
  WalletTransferDialog,
  WalletWithdrawDialog,
  WalletWithdrawals,
  useWallet,
  useWithdrawals,
} from '~/features/wallet';

/**
 * XUI-6: balances per wallet type, deposit, withdraw with OTP step-up, transfer, the withdraw
 * address book (XUI-24) and the withdrawal history.
 */
const { t } = useI18n();
const walletError = useErrorMessage('wallet');
const wallet = useWallet();
const withdrawals = useWithdrawals();
const faucet = useFaucetStore();
const topupOpen = ref(false);
const transferOpen = ref(false);
const depositOpen = ref(false);
const withdrawOpen = ref(false);

useHead({ title: () => t('app.wallet.title') });
const scaleOf = (assetId: string) => wallet.assets.value.find((a) => a.id === assetId)?.scale ?? null;
const chainIds = computed(() => [
  ...new Set(wallet.assets.value.flatMap((a) => [...a.depositChains, ...a.withdrawChains])),
]);
const markets = useSpotMarkets();
onMounted(() => Promise.all([faucet.refresh(), wallet.refresh(), withdrawals.refresh(), markets.refresh()]));

/** XUI-30: every wallet's balances, available and in orders, valued in USDT at the last spot price. */
const ESTIMATE_QUOTE = 'USDT';
const estimate = computed(() => {
  const quote = wallet.assets.value.find((a) => a.code === ESTIMATE_QUOTE);
  if (!quote || !wallet.loaded.value) return null;
  const priceOf = (assetId: string) =>
    markets.markets.value.find((m) => m.baseAssetId === assetId && m.quoteAssetId === quote.id)?.lastPrice;
  const { minor, partial } = estimateValue(
    wallet.rows.value.map((r) => ({
      assetId: r.assetId,
      code: r.code,
      scale: r.scale,
      minor: BigInt(r.availableMinor) + BigInt(r.lockedMinor),
    })),
    quote,
    priceOf,
  );
  return { text: formatAssetAmount(minor, quote.scale, quote.code), code: quote.code, partial };
});
// XUI-8, XUI-25: the private `balances` frame reloads the balances; a reconnect resyncs both.
useRealtimeEvent(
  'balances',
  () => void wallet.refresh(),
  () => void Promise.all([wallet.refresh(), withdrawals.refresh()]),
);
</script>

<template>
  <section class="flex flex-col gap-6">
    <header class="grid gap-4 lg:grid-cols-2">
      <h1 class="text-2xl font-extrabold lg:col-span-2">{{ $t('app.wallet.title') }}</h1>
      <div class="rounded-xl border border-border bg-card p-4" data-testid="wallet-estimate">
        <p class="text-xs text-muted-foreground">{{ $t('wallet.estimate.label') }}</p>
        <Skeleton v-if="!estimate" class="mt-1 h-8 w-40" />
        <p v-else class="mt-1 flex flex-wrap items-baseline gap-x-1.5">
          <span class="num text-2xl font-extrabold">≈ {{ estimate.text }}</span>
          <span class="text-sm font-semibold text-muted-foreground">{{ estimate.code }}</span>
        </p>
        <p v-if="estimate?.partial" class="mt-1 text-xs text-muted-foreground">
          {{ $t('wallet.estimate.partial') }}
        </p>
      </div>
      <!-- XUI-30: the actions are one row of equal cells, icon over label, so they never wrap beside the title. -->
      <div class="grid auto-cols-fr grid-flow-col gap-2 lg:*:h-full" data-testid="wallet-actions">
        <Button
          v-if="faucet.enabled"
          type="button"
          class="h-auto min-h-16 flex-col gap-1 px-1 py-2 text-xs whitespace-normal"
          :disabled="!wallet.loaded.value || faucet.paused || faucet.assets.length === 0"
          :title="faucet.paused ? $t('faucet.paused') : undefined"
          @click="topupOpen = true"
        >
          <Droplets class="size-5" aria-hidden="true" />
          <span class="text-center leading-tight">{{ $t('faucet.topup.open') }}</span>
        </Button>
        <Button
          type="button"
          :variant="faucet.enabled ? 'outline' : 'default'"
          class="h-auto min-h-16 flex-col gap-1 px-1 py-2 text-xs whitespace-normal"
          :disabled="!wallet.loaded.value"
          @click="depositOpen = true"
        >
          <ArrowDownToLine class="size-5" aria-hidden="true" />
          <span class="text-center leading-tight">{{ $t('wallet.deposit.open') }}</span>
        </Button>
        <Button
          type="button"
          variant="outline"
          class="h-auto min-h-16 flex-col gap-1 px-1 py-2 text-xs whitespace-normal"
          :disabled="!wallet.loaded.value || faucet.enabled"
          :title="faucet.enabled ? $t('faucet.withdrawOff') : undefined"
          @click="withdrawOpen = true"
        >
          <ArrowUpFromLine class="size-5" aria-hidden="true" />
          <span class="text-center leading-tight">{{ $t('wallet.withdraw.open') }}</span>
        </Button>
        <Button
          type="button"
          variant="outline"
          class="h-auto min-h-16 flex-col gap-1 px-1 py-2 text-xs whitespace-normal"
          :disabled="!wallet.loaded.value"
          @click="transferOpen = true"
        >
          <ArrowLeftRight class="size-5" aria-hidden="true" />
          <span class="text-center leading-tight">{{ $t('wallet.transfer.open') }}</span>
        </Button>
      </div>
    </header>

    <p v-if="faucet.enabled && faucet.paused" class="text-sm text-muted-foreground" role="status">
      {{ $t('faucet.paused') }}
    </p>
    <p v-if="faucet.enabled" class="text-sm text-muted-foreground">{{ $t('faucet.withdrawOff') }}</p>

    <LoadError
      v-if="wallet.failure.value && !wallet.loaded.value"
      :message="walletError(wallet.failure.value)"
      @retry="wallet.refresh"
    />
    <div v-else-if="!wallet.loaded.value" class="grid gap-4 md:grid-cols-2 2xl:grid-cols-4">
      <Skeleton v-for="n in 4" :key="n" class="h-32 rounded-xl" />
    </div>
    <WalletBalances v-else :groups="wallet.byWallet.value" />

    <div class="grid grid-cols-1 items-start gap-6 *:min-w-0 2xl:grid-cols-2">
      <WalletAddressBook :chain-ids="chainIds" />

      <WalletWithdrawals
        :items="withdrawals.items.value"
        :has-more="withdrawals.hasMore.value"
        :loading="withdrawals.loading.value"
        :loaded="withdrawals.loaded.value"
        :failure="withdrawals.loadFailure.value"
        @more="withdrawals.loadMore"
        @retry="withdrawals.refresh"
      />
    </div>

    <FaucetTopupDialog v-model:open="topupOpen" :scale-of="scaleOf" @done="wallet.refresh" />
    <WalletTransferDialog v-model:open="transferOpen" :wallet="wallet" />
    <WalletDepositDialog v-model:open="depositOpen" :wallet="wallet" />
    <WalletWithdrawDialog v-model:open="withdrawOpen" :wallet="wallet" :withdrawals="withdrawals" />
  </section>
</template>
