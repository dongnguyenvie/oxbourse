<script setup lang="ts">
import { onMounted, ref } from 'vue';
import { useHead, useI18n } from '#imports';
import LoadError from '~/shared/components/load-error.vue';
import { Button } from '~/shared/ui/button';
import { Skeleton } from '~/shared/ui/skeleton';
import { useErrorMessage } from '~/core/api/composables/use-error-message';
import { WalletBalances, WalletTransferDialog, useWallet } from '~/features/wallet';

/** XUI-6: balances per wallet type and the transfer dialog. */
const { t } = useI18n();
const walletError = useErrorMessage('wallet');
const wallet = useWallet();
const transferOpen = ref(false);

useHead({ title: () => t('app.wallet.title') });
onMounted(wallet.refresh);
</script>

<template>
  <section class="flex flex-col gap-6 px-4 py-6 md:px-8">
    <header class="flex items-center justify-between gap-4">
      <h1 class="text-2xl font-extrabold">{{ $t('app.wallet.title') }}</h1>
      <Button type="button" :disabled="!wallet.loaded.value" @click="transferOpen = true">
        {{ $t('wallet.transfer.open') }}
      </Button>
    </header>

    <LoadError
      v-if="wallet.failure.value && !wallet.loaded.value"
      :message="walletError(wallet.failure.value)"
      @retry="wallet.refresh"
    />
    <div v-else-if="!wallet.loaded.value" class="grid gap-4 md:grid-cols-2">
      <Skeleton v-for="n in 4" :key="n" class="h-32 rounded-xl" />
    </div>
    <WalletBalances v-else :groups="wallet.byWallet.value" />

    <WalletTransferDialog v-model:open="transferOpen" :wallet="wallet" />
  </section>
</template>
