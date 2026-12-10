<script setup lang="ts">
import { computed, onMounted, ref } from 'vue';
import { useHead, useI18n } from '#imports';
import LoadError from '~/shared/components/load-error.vue';
import { Button } from '~/shared/ui/button';
import { Skeleton } from '~/shared/ui/skeleton';
import { useErrorMessage } from '~/core/api/composables/use-error-message';
import { useRealtimeEvent } from '~/core/api/realtime';
import { FaucetTopupDialog, useFaucetStore } from '~/features/faucet';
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
onMounted(() => Promise.all([faucet.refresh(), wallet.refresh(), withdrawals.refresh()]));
// XUI-8, XUI-25: the private `balances` frame reloads the balances; a reconnect resyncs both.
useRealtimeEvent(
  'balances',
  () => void wallet.refresh(),
  () => void Promise.all([wallet.refresh(), withdrawals.refresh()]),
);
</script>

<template>
  <section class="flex flex-col gap-6 px-4 py-6 md:px-8">
    <header class="flex items-center justify-between gap-4">
      <h1 class="text-2xl font-extrabold">{{ $t('app.wallet.title') }}</h1>
      <div class="flex flex-wrap gap-2">
        <Button
          v-if="faucet.enabled"
          type="button"
          :disabled="!wallet.loaded.value || faucet.paused || faucet.assets.length === 0"
          :title="faucet.paused ? $t('faucet.paused') : undefined"
          @click="topupOpen = true"
        >
          {{ $t('faucet.topup.open') }}
        </Button>
        <Button type="button" :disabled="!wallet.loaded.value" @click="depositOpen = true">
          {{ $t('wallet.deposit.open') }}
        </Button>
        <Button
          type="button"
          variant="outline"
          :disabled="!wallet.loaded.value || faucet.enabled"
          :title="faucet.enabled ? $t('faucet.withdrawOff') : undefined"
          @click="withdrawOpen = true"
        >
          {{ $t('wallet.withdraw.open') }}
        </Button>
        <Button type="button" variant="outline" :disabled="!wallet.loaded.value" @click="transferOpen = true">
          {{ $t('wallet.transfer.open') }}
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
    <div v-else-if="!wallet.loaded.value" class="grid gap-4 md:grid-cols-2">
      <Skeleton v-for="n in 4" :key="n" class="h-32 rounded-xl" />
    </div>
    <WalletBalances v-else :groups="wallet.byWallet.value" />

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

    <FaucetTopupDialog v-model:open="topupOpen" :scale-of="scaleOf" @done="wallet.refresh" />
    <WalletTransferDialog v-model:open="transferOpen" :wallet="wallet" />
    <WalletDepositDialog v-model:open="depositOpen" :wallet="wallet" />
    <WalletWithdrawDialog v-model:open="withdrawOpen" :wallet="wallet" :withdrawals="withdrawals" />
  </section>
</template>
