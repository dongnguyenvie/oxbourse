<script setup lang="ts">
import { computed, ref, watch } from 'vue';
import { ErrorCode, OTP, toDisplay } from '@repo/core';
import { useI18n } from '#imports';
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
import { PinInput, PinInputGroup, PinInputSlot } from '~/shared/ui/pin-input';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '~/shared/ui/select';
import { useStepUp } from '../composables/use-step-up';
import type { WalletState } from '../composables/use-wallet';
import type { useWithdrawals } from '../composables/use-withdrawals';

/**
 * XUI-6, WAL-20, SEC-9: withdraw from the funding wallet. Two steps: the form, then the email
 * code that opens the step-up window; the request goes out once the code is verified. Staff
 * review (WAL-21) happens after the request and shows in the history.
 */
const props = defineProps<{ wallet: WalletState; withdrawals: ReturnType<typeof useWithdrawals> }>();
const open = defineModel<boolean>('open', { required: true });

const { t, locale } = useI18n();
const walletError = useErrorMessage('wallet');
const stepUp = useStepUp();

const CODE_LENGTH = OTP.codeLength;
const stage = ref<'form' | 'code'>('form');
const assetId = ref('');
const chainId = ref<number | null>(null);
const amount = ref('');
const address = ref('');
const digits = ref<number[]>([]);

const withdrawAssets = computed(() => props.wallet.assets.value.filter((a) => a.withdrawChains.length > 0));
const asset = computed(() => withdrawAssets.value.find((a) => a.id === assetId.value) ?? null);
const available = computed(() =>
  asset.value ? toDisplay(props.wallet.availableMinor(asset.value.id, 'funding'), asset.value.scale) : '',
);
const busy = computed(() => stepUp.pending.value || props.withdrawals.submitting.value);
const message = computed(() => walletError(stepUp.failure.value ?? props.withdrawals.failure.value));
const canContinue = computed(
  () =>
    !!asset.value &&
    chainId.value !== null &&
    amount.value.trim() !== '' &&
    address.value.trim() !== '' &&
    !busy.value,
);

watch(open, (isOpen) => {
  if (!isOpen) return;
  assetId.value = withdrawAssets.value[0]?.id ?? '';
  amount.value = '';
  address.value = '';
  digits.value = [];
  stage.value = 'form';
  stepUp.reset();
  props.withdrawals.reset();
});
watch(
  asset,
  (a) => {
    chainId.value = a?.withdrawChains[0] ?? null;
  },
  { immediate: true },
);

async function send(): Promise<boolean> {
  if (!asset.value || chainId.value === null) return false;
  const ok = await props.withdrawals.submit(
    { asset: asset.value, chainId: chainId.value, amount: amount.value, address: address.value },
    props.wallet.availableMinor(asset.value.id, 'funding'),
  );
  if (ok) {
    open.value = false;
    pushAlert(t('wallet.withdraw.done'), { status: 'success' });
    await Promise.all([props.wallet.refresh(), props.withdrawals.refresh()]);
    return true;
  }
  if (props.withdrawals.failure.value?.code === ErrorCode.STEP_UP_REQUIRED) {
    stepUp.reset();
    await askCode();
  }
  return false;
}

async function askCode() {
  digits.value = [];
  if (await stepUp.request(locale.value === 'vi' ? 'vi' : 'en')) stage.value = 'code';
}

/** Form step: a fresh window sends at once; otherwise the member is emailed a code. */
async function next() {
  if (stepUp.fresh()) {
    await send();
    return;
  }
  props.withdrawals.failure.value = null;
  await askCode();
}

async function confirm() {
  const code = digits.value.join('');
  if (code.length !== CODE_LENGTH || busy.value) return;
  if (!(await stepUp.verify(code))) {
    digits.value = [];
    return;
  }
  await send();
}
</script>

<template>
  <Dialog v-model:open="open">
    <DialogContent class="max-w-md rounded-xl">
      <DialogHeader>
        <DialogTitle>{{ $t('wallet.withdraw.title') }}</DialogTitle>
        <DialogDescription>
          {{ stage === 'form' ? $t('wallet.withdraw.description') : $t('wallet.withdraw.codeSent') }}
        </DialogDescription>
      </DialogHeader>

      <form v-if="stage === 'form'" class="flex flex-col gap-4" @submit.prevent="next">
        <div class="grid grid-cols-2 gap-3">
          <div class="flex flex-col gap-2">
            <Label>{{ $t('wallet.asset') }}</Label>
            <Select v-model="assetId">
              <SelectTrigger><SelectValue /></SelectTrigger>
              <SelectContent>
                <SelectItem v-for="a in withdrawAssets" :key="a.id" :value="a.id">{{ a.code }}</SelectItem>
              </SelectContent>
            </Select>
          </div>
          <div class="flex flex-col gap-2">
            <Label>{{ $t('wallet.withdraw.network') }}</Label>
            <Select
              :model-value="chainId === null ? '' : String(chainId)"
              @update:model-value="(v: unknown) => (chainId = Number(v))"
            >
              <SelectTrigger><SelectValue /></SelectTrigger>
              <SelectContent>
                <SelectItem v-for="c in asset?.withdrawChains ?? []" :key="c" :value="String(c)">
                  {{ $t('wallet.withdraw.chain', { chain: c }) }}
                </SelectItem>
              </SelectContent>
            </Select>
          </div>
        </div>

        <div class="flex flex-col gap-2">
          <Label for="wallet-withdraw-address">{{ $t('wallet.withdraw.address') }}</Label>
          <Input
            id="wallet-withdraw-address"
            v-model="address"
            autocomplete="off"
            spellcheck="false"
            class="font-mono text-sm"
            :placeholder="`0x${String.fromCharCode(8230)}`"
          />
        </div>

        <div class="flex flex-col gap-2">
          <div class="flex items-baseline justify-between">
            <Label for="wallet-withdraw-amount">{{ $t('wallet.transfer.amount') }}</Label>
            <span v-if="asset" class="font-mono text-xs tabular-nums text-muted-foreground">
              {{ $t('wallet.transfer.available', { amount: available, code: asset.code }) }}
            </span>
          </div>
          <Input
            id="wallet-withdraw-amount"
            v-model="amount"
            inputmode="decimal"
            autocomplete="off"
            class="font-mono tabular-nums"
            placeholder="0.00"
          />
          <p class="text-xs text-muted-foreground">{{ $t('wallet.withdraw.feeNote') }}</p>
        </div>

        <SharedFormError :message="message" />

        <DialogFooter>
          <Button type="button" variant="outline" @click="open = false">{{
            $t('wallet.transfer.cancel')
          }}</Button>
          <Button type="submit" :disabled="!canContinue">{{ $t('wallet.withdraw.continue') }}</Button>
        </DialogFooter>
      </form>

      <form v-else class="flex flex-col items-center gap-4" @submit.prevent="confirm">
        <PinInput
          v-model="digits"
          otp
          type="number"
          :disabled="busy"
          :aria-label="$t('wallet.withdraw.codeLabel')"
          @complete="confirm"
        >
          <PinInputGroup>
            <PinInputSlot
              v-for="(_, index) in CODE_LENGTH"
              :key="index"
              :index="index"
              :aria-invalid="!!message"
              autocomplete="one-time-code"
            />
          </PinInputGroup>
        </PinInput>

        <SharedFormError center :message="message" />

        <DialogFooter class="w-full">
          <Button type="button" variant="outline" :disabled="busy" @click="stage = 'form'">{{
            $t('wallet.withdraw.back')
          }}</Button>
          <Button type="submit" :disabled="busy || digits.join('').length !== CODE_LENGTH">
            {{ $t('wallet.withdraw.submit') }}
          </Button>
        </DialogFooter>
      </form>
    </DialogContent>
  </Dialog>
</template>
