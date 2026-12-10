<script setup lang="ts">
import { computed, ref, watch } from 'vue';
import { useI18n } from '#imports';
import { ErrorCode, toDisplay } from '@repo/core';
import { useErrorMessage } from '~/core/api/composables/use-error-message';
import { pushAlert } from '~/core/shell/alerts-store';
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
import { useFaucetTopup } from '../composables/use-faucet-topup';
import { limitKind, limitParams, maxTopup } from '../faucet-rules';
import { formatAssetAmount } from '~/shared/utils/format-amount';
import { useFaucetStore } from '../faucet-store';

/**
 * FCT-10: top up the funding wallet from the demo faucet. The caps come from `faucetStatus`
 * (FCT-5) and what is left today from `getFaucetAllowance` (FCT-6); the server stays the judge
 * of the daily total (FCT-25). `scaleOf` gives an asset's decimals from the wallet's asset list.
 */
const props = defineProps<{ scaleOf: (assetId: string) => number | null }>();
const emit = defineEmits<{ done: [] }>();
const open = defineModel<boolean>('open', { required: true });

const { t } = useI18n();
const faucetError = useErrorMessage('faucet');
const faucet = useFaucetStore();
const topup = useFaucetTopup();

const code = ref('');
const amount = ref('');

const asset = computed(() => faucet.assets.find((a) => a.asset === code.value) ?? null);
const scale = computed(() => (asset.value ? props.scaleOf(asset.value.assetId) : null));
const perRequest = computed(() =>
  asset.value && scale.value !== null
    ? formatAssetAmount(BigInt(asset.value.perRequestMax), scale.value, asset.value.asset)
    : '',
);
const daily = computed(() =>
  asset.value && scale.value !== null
    ? formatAssetAmount(BigInt(asset.value.dailyMax), scale.value, asset.value.asset)
    : '',
);
const left = computed(() => (asset.value ? (topup.leftToday.value[asset.value.asset] ?? null) : null));
const leftLabel = computed(() =>
  asset.value && scale.value !== null && left.value !== null
    ? formatAssetAmount(BigInt(left.value), scale.value, asset.value.asset)
    : null,
);
const max = computed(() =>
  asset.value && left.value !== null ? maxTopup(asset.value.perRequestMax, left.value) : null,
);
function fillMax() {
  if (max.value === null || scale.value === null) return;
  // every decimal of the scale, less the trailing zeros: the field must hold the exact amount
  amount.value = toDisplay(max.value, scale.value)
    .replace(/(\.\d*?)0+$/, '$1')
    .replace(/\.$/, '');
  topup.failure.value = null;
}
// XUI-25: the limit extras arrive in minor units and read in coins.
const message = computed(() => {
  const failure = topup.failure.value;
  if (!failure) return null;
  const coins =
    asset.value && scale.value !== null
      ? limitParams(failure.extras, scale.value, asset.value.asset, formatAssetAmount)
      : {};
  // FCT-10: the per-top-up cap and the daily cap read differently
  if (
    failure.code === ErrorCode.FAUCET_LIMIT_EXCEEDED &&
    asset.value &&
    limitKind(failure.extras, asset.value.perRequestMax) === 'perRequest'
  )
    return t('faucet.errors.perRequestExceeded', coins);
  return faucetError(failure, coins);
});
const canSubmit = computed(
  () => !!asset.value && scale.value !== null && amount.value.trim() !== '' && !topup.submitting.value,
);

watch(open, (isOpen) => {
  if (!isOpen) return;
  code.value = faucet.assets[0]?.asset ?? '';
  amount.value = '';
  topup.reset();
  void topup.loadAllowance();
});
// A refusal speaks of one asset's caps.
watch(code, () => (topup.failure.value = null));

async function submit() {
  if (!asset.value || scale.value === null) return;
  const ok = await topup.submit({
    asset: asset.value.asset,
    scale: scale.value,
    perRequestMax: asset.value.perRequestMax,
    dailyMax: asset.value.dailyMax,
    leftToday: left.value,
    amount: amount.value,
  });
  if (!ok) return;
  open.value = false;
  pushAlert(t('faucet.topup.done'), { status: 'success' });
  emit('done');
}
</script>

<template>
  <Dialog v-model:open="open">
    <DialogContent class="max-w-md rounded-xl">
      <DialogHeader>
        <DialogTitle>{{ $t('faucet.topup.title') }}</DialogTitle>
        <DialogDescription>{{ $t('faucet.topup.description') }}</DialogDescription>
      </DialogHeader>

      <form class="flex flex-col gap-4" @submit.prevent="submit">
        <div class="flex flex-col gap-2">
          <Label for="faucet-topup-asset">{{ $t('faucet.topup.asset') }}</Label>
          <Select v-model="code">
            <SelectTrigger id="faucet-topup-asset"><SelectValue /></SelectTrigger>
            <SelectContent>
              <SelectItem v-for="a in faucet.assets" :key="a.asset" :value="a.asset">{{
                a.asset
              }}</SelectItem>
            </SelectContent>
          </Select>
        </div>

        <div class="flex flex-col gap-2">
          <Label for="faucet-topup-amount">{{ $t('faucet.topup.amount') }}</Label>
          <div class="flex gap-2">
            <Input
              id="faucet-topup-amount"
              v-model="amount"
              inputmode="decimal"
              autocomplete="off"
              class="num"
              placeholder="0.00"
            />
            <Button type="button" variant="outline" :disabled="!max || scale === null" @click="fillMax">{{
              $t('faucet.topup.max')
            }}</Button>
          </div>
        </div>

        <dl v-if="asset" class="grid grid-cols-[1fr_auto] gap-x-4 gap-y-1 text-sm text-muted-foreground">
          <dt>{{ $t('faucet.topup.perRequest') }}</dt>
          <dd class="num">{{ perRequest }} {{ asset.asset }}</dd>
          <dt>{{ $t('faucet.topup.daily') }}</dt>
          <dd class="num">{{ daily }} {{ asset.asset }}</dd>
          <template v-if="leftLabel !== null">
            <dt>{{ $t('faucet.topup.leftToday') }}</dt>
            <dd class="num">{{ leftLabel }} {{ asset.asset }}</dd>
          </template>
          <dt>{{ $t('faucet.topup.to') }}</dt>
          <dd>{{ $t('wallet.types.funding') }}</dd>
        </dl>

        <SharedFormError :message="message" />

        <DialogFooter>
          <Button type="button" variant="outline" @click="open = false">{{
            $t('faucet.topup.cancel')
          }}</Button>
          <Button type="submit" :disabled="!canSubmit">{{ $t('faucet.topup.submit') }}</Button>
        </DialogFooter>
      </form>
    </DialogContent>
  </Dialog>
</template>
