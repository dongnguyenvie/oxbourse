<script setup lang="ts">
import { onMounted, ref } from 'vue';
import { useHead, useI18n } from '#imports';
import LoadError from '~/shared/components/load-error.vue';
import { Button } from '~/shared/ui/button';
import { Skeleton } from '~/shared/ui/skeleton';
import { useErrorMessage } from '~/core/api/composables/use-error-message';
import { FaucetTopupDialog, useFaucetStore } from '~/features/faucet';
import {
  WalletBalances,
  WalletDepositDialog,
  WalletTransferDialog,
  WalletWithdrawDialog,
  WalletWithdrawals,
  useWallet,
  useWithdrawals,
} from '~/features/wallet';

/** XUI-6: balances per wallet type, deposit, withdraw with OTP step-up, transfer, and the withdrawal history. */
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
onMounted(() => Promise.all([faucet.refresh(), wallet.refresh(), withdrawals.refresh()]));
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

    <WalletWithdrawals
      v-if="withdrawals.loaded.value"
      :items="withdrawals.items.value"
      :has-more="withdrawals.hasMore.value"
      :loading="withdrawals.loading.value"
      @more="withdrawals.loadMore"
    />

    <FaucetTopupDialog v-model:open="topupOpen" :scale-of="scaleOf" @done="wallet.refresh" />
    <WalletTransferDialog v-model:open="transferOpen" :wallet="wallet" />
    <WalletDepositDialog v-model:open="depositOpen" :wallet="wallet" />
    <WalletWithdrawDialog v-model:open="withdrawOpen" :wallet="wallet" :withdrawals="withdrawals" />
  </section>
</template>
