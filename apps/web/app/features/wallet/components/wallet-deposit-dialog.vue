<script setup lang="ts">
import { computed, ref, watch } from 'vue';
import QRCode from 'qrcode';
import { useI18n } from '#imports';
import { useErrorMessage } from '~/core/api/composables/use-error-message';
import { pushAlert } from '~/core/shell/alerts-store';
import SharedFormError from '~/shared/components/form-error.vue';
import { Button } from '~/shared/ui/button';
import { Dialog, DialogContent, DialogDescription, DialogHeader, DialogTitle } from '~/shared/ui/dialog';
import { Label } from '~/shared/ui/label';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '~/shared/ui/select';
import { Skeleton } from '~/shared/ui/skeleton';
import { useDepositAddress } from '../composables/use-deposit-address';
import type { WalletState } from '../composables/use-wallet';

/**
 * XUI-6, WAL-10: the member's deposit address for an asset, with a QR code and the Sepolia
 * warning. The same address serves every EVM network; deposits are credited after the
 * network's confirmations.
 */
const props = defineProps<{ wallet: WalletState }>();
const open = defineModel<boolean>('open', { required: true });

const { t } = useI18n();
const walletError = useErrorMessage('wallet');
const deposit = useDepositAddress();
const assetId = ref('');
const qr = ref('');

const depositAssets = computed(() => props.wallet.assets.value.filter((a) => a.depositChains.length > 0));
const asset = computed(() => depositAssets.value.find((a) => a.id === assetId.value) ?? null);
const message = computed(() => walletError(deposit.failure.value));

async function load() {
  qr.value = '';
  if (!asset.value) return;
  await deposit.load(asset.value.code);
  if (deposit.result.value) {
    qr.value = await QRCode.toDataURL(deposit.result.value.address, { margin: 1, width: 192 });
  }
}

watch(open, (isOpen) => {
  if (!isOpen) return;
  assetId.value = depositAssets.value[0]?.id ?? '';
});
watch(assetId, load);

async function copy() {
  if (!deposit.result.value) return;
  await navigator.clipboard.writeText(deposit.result.value.address);
  pushAlert(t('wallet.deposit.copied'), { status: 'success' });
}
</script>

<template>
  <Dialog v-model:open="open">
    <DialogContent class="max-w-md rounded-xl">
      <DialogHeader>
        <DialogTitle>{{ $t('wallet.deposit.title') }}</DialogTitle>
        <DialogDescription>{{ $t('wallet.deposit.description') }}</DialogDescription>
      </DialogHeader>

      <div class="flex flex-col gap-4">
        <div class="flex flex-col gap-2">
          <Label for="wallet-deposit-asset">{{ $t('wallet.asset') }}</Label>
          <Select v-model="assetId">
            <SelectTrigger id="wallet-deposit-asset"><SelectValue /></SelectTrigger>
            <SelectContent>
              <SelectItem v-for="a in depositAssets" :key="a.id" :value="a.id">{{ a.code }}</SelectItem>
            </SelectContent>
          </Select>
        </div>

        <p class="rounded-md border border-warning/40 bg-warning/10 p-3 text-sm" role="note">
          {{ $t('wallet.deposit.warning') }}
        </p>

        <Skeleton v-if="deposit.loading.value" class="h-48 rounded-xl" />
        <div v-else-if="deposit.result.value" class="flex flex-col items-center gap-3">
          <img
            v-if="qr"
            :src="qr"
            :alt="$t('wallet.deposit.qrAlt')"
            class="size-48 rounded-md bg-white p-1"
          />
          <p class="break-all text-center font-mono text-sm">{{ deposit.result.value.address }}</p>
          <Button type="button" variant="outline" @click="copy">{{ $t('wallet.deposit.copy') }}</Button>
          <ul class="w-full text-xs text-muted-foreground">
            <li v-for="n in deposit.result.value.networks" :key="n.chainId">
              {{
                $t('wallet.deposit.network', {
                  chain: n.chainId,
                  confirmations: n.confirmations,
                })
              }}
            </li>
          </ul>
        </div>

        <SharedFormError :message="message" />
      </div>
    </DialogContent>
  </Dialog>
</template>
