<script setup lang="ts">
import { computed, ref, watch, type Ref } from 'vue';
import { useErrorMessage } from '~/core/api/composables/use-error-message';
import { pushAlert } from '~/core/shell/alerts-store';
import { useI18n } from '#imports';
import SharedFormError from '~/shared/components/form-error.vue';
import { Button } from '~/shared/ui/button';
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from '~/shared/ui/dialog';
import { Input } from '~/shared/ui/input';
import { Label } from '~/shared/ui/label';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '~/shared/ui/select';
import { formatAssetAmount } from '~/shared/utils/format-amount';
import { useWalletTransfer } from '../composables/use-wallet-transfer';
import type { WalletState } from '../composables/use-wallet';
import { WALLET_TYPES, type WalletType } from '../wallet-types';

/**
 * XUI-6: transfer between the member's own wallets. The amount is typed as a decimal and
 * checked against the asset's scale (XUI-7); the available balance of the source wallet is
 * shown, and the wallet list refreshes after a transfer.
 */
const props = defineProps<{ wallet: WalletState }>();
const open = defineModel<boolean>('open', { required: true });

const { t } = useI18n();
const walletError = useErrorMessage('wallet');
const transfer = useWalletTransfer();

const assetId = ref('');
const from = ref<WalletType>('funding');
const to = ref<WalletType>('spot');
const amount = ref('');

const asset = computed(() => props.wallet.assets.value.find((a) => a.id === assetId.value) ?? null);
const available = computed(() =>
  asset.value
    ? formatAssetAmount(
        props.wallet.availableMinor(asset.value.id, from.value),
        asset.value.scale,
        asset.value.code,
      )
    : '',
);
const message = computed(() => walletError(transfer.failure.value));
const canSubmit = computed(
  () => !!asset.value && from.value !== to.value && amount.value.trim() !== '' && !transfer.submitting.value,
);

watch(open, (isOpen) => {
  if (!isOpen) return;
  assetId.value = props.wallet.assets.value[0]?.id ?? '';
  from.value = 'funding';
  to.value = 'spot';
  amount.value = '';
  transfer.reset();
});

function pick(target: Ref<WalletType>, other: Ref<WalletType>, value: unknown) {
  const next = value as WalletType;
  if (next === other.value) other.value = target.value;
  target.value = next;
}

const pickFrom = (v: unknown) => pick(from, to, v);
const pickTo = (v: unknown) => pick(to, from, v);

async function submit() {
  if (!asset.value) return;
  const ok = await transfer.submit({
    asset: asset.value,
    from: from.value,
    to: to.value,
    amount: amount.value,
    availableMinor: props.wallet.availableMinor(asset.value.id, from.value),
  });
  if (!ok) return;
  open.value = false;
  pushAlert(t('wallet.transfer.done'), { status: 'success' });
  await props.wallet.refresh();
}
</script>

<template>
  <Dialog v-model:open="open">
    <DialogContent class="max-w-md rounded-xl">
      <DialogHeader>
        <DialogTitle>{{ $t('wallet.transfer.title') }}</DialogTitle>
        <DialogDescription>{{ $t('wallet.transfer.description') }}</DialogDescription>
      </DialogHeader>

      <form class="flex flex-col gap-4" @submit.prevent="submit">
        <div class="flex flex-col gap-2">
          <Label for="wallet-transfer-asset">{{ $t('wallet.asset') }}</Label>
          <Select v-model="assetId">
            <SelectTrigger id="wallet-transfer-asset"><SelectValue /></SelectTrigger>
            <SelectContent>
              <SelectItem v-for="a in wallet.assets.value" :key="a.id" :value="a.id">
                {{ a.code }}
              </SelectItem>
            </SelectContent>
          </Select>
        </div>

        <div class="grid grid-cols-2 gap-3">
          <div class="flex flex-col gap-2">
            <Label for="wallet-transfer-from">{{ $t('wallet.transfer.from') }}</Label>
            <Select :model-value="from" @update:model-value="(v: unknown) => pickFrom(v)">
              <SelectTrigger id="wallet-transfer-from"><SelectValue /></SelectTrigger>
              <SelectContent>
                <SelectItem v-for="type in WALLET_TYPES" :key="type" :value="type">
                  {{ $t(`wallet.types.${type}`) }}
                </SelectItem>
              </SelectContent>
            </Select>
          </div>
          <div class="flex flex-col gap-2">
            <Label for="wallet-transfer-to">{{ $t('wallet.transfer.to') }}</Label>
            <Select :model-value="to" @update:model-value="(v: unknown) => pickTo(v)">
              <SelectTrigger id="wallet-transfer-to"><SelectValue /></SelectTrigger>
              <SelectContent>
                <SelectItem v-for="type in WALLET_TYPES" :key="type" :value="type">
                  {{ $t(`wallet.types.${type}`) }}
                </SelectItem>
              </SelectContent>
            </Select>
          </div>
        </div>

        <div class="flex flex-col gap-2">
          <div class="flex items-baseline justify-between">
            <Label for="wallet-transfer-amount">{{ $t('wallet.transfer.amount') }}</Label>
            <span v-if="asset" class="font-mono text-xs tabular-nums text-muted-foreground">
              {{ $t('wallet.transfer.available', { amount: available, code: asset.code }) }}
            </span>
          </div>
          <Input
            id="wallet-transfer-amount"
            v-model="amount"
            inputmode="decimal"
            autocomplete="off"
            class="num"
            placeholder="0.00"
          />
        </div>

        <SharedFormError :message="message" />

        <DialogFooter>
          <Button type="button" variant="outline" @click="open = false">{{
            $t('wallet.transfer.cancel')
          }}</Button>
          <Button type="submit" :disabled="!canSubmit">{{ $t('wallet.transfer.submit') }}</Button>
        </DialogFooter>
      </form>
    </DialogContent>
  </Dialog>
</template>
