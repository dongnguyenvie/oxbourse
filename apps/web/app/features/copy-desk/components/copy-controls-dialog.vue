<script setup lang="ts">
import { computed, ref, watch } from 'vue';
import { useI18n } from '#imports';
import { useErrorMessage } from '~/core/api/composables/use-error-message';
import type {
  CopyMode,
  CopyWalletView,
  UpdateMyCopyWalletInputBody,
} from '~/core/api/__generated__/member/models';
import { errorFailure, type ApiFailure } from '~/core/api/api-errors';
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
import {
  COPY_MODES,
  invalid,
  MAX_FOLLOW_LEVERAGE,
  MAX_LOSS_BPS,
  MAX_STOP_LOSS_BPS,
  MAX_TAKE_PROFIT_BPS,
  parsePercent,
  parseUsdt,
  percent,
  USDT_SCALE,
} from '../copy-desk-format';
import { toDisplay } from '@repo/core';

/** XUI-20: the controls of one copy wallet (`updateMyCopyWallet`, CPY-15); amounts stay minor units. */
const props = defineProps<{
  wallet: CopyWalletView;
  save: (body: UpdateMyCopyWalletInputBody) => Promise<void>;
}>();
const open = defineModel<boolean>('open', { required: true });

const { t } = useI18n();
const copyError = useErrorMessage('copyDesk');
const failure = ref<ApiFailure | null>(null);
const saving = ref(false);
const form = ref({
  mode: 'fixed_ratio' as CopyMode,
  fixedMargin: '',
  leverage: '',
  takeProfit: '',
  stopLoss: '',
  maxLoss: '',
});

watch(open, (isOpen) => {
  if (!isOpen) return;
  const w = props.wallet;
  failure.value = null;
  form.value = {
    mode: w.mode,
    fixedMargin: w.fixedMargin ? toDisplay(BigInt(w.fixedMargin), USDT_SCALE) : '',
    leverage: w.leverage ? String(w.leverage) : '',
    takeProfit: w.takeProfitBps ? percent(w.takeProfitBps) : '',
    stopLoss: w.stopLossBps ? percent(w.stopLossBps) : '',
    maxLoss: w.maxLossBps ? percent(w.maxLossBps) : '',
  };
});

const message = computed(() => copyError(failure.value));

async function submit() {
  const f = form.value;
  const fixedMargin = f.mode === 'fixed_amount' ? parseUsdt(f.fixedMargin) : null;
  const leverage = f.leverage.trim() === '' ? 0 : Number(f.leverage);
  const takeProfitBps = parsePercent(f.takeProfit, MAX_TAKE_PROFIT_BPS);
  const stopLossBps = parsePercent(f.stopLoss, MAX_STOP_LOSS_BPS);
  const maxLossBps = parsePercent(f.maxLoss, MAX_LOSS_BPS);
  if (
    (f.mode === 'fixed_amount' && !fixedMargin) ||
    !Number.isInteger(leverage) ||
    leverage < 0 ||
    leverage > MAX_FOLLOW_LEVERAGE ||
    takeProfitBps === null ||
    stopLossBps === null ||
    maxLossBps === null
  ) {
    failure.value = invalid();
    return;
  }
  saving.value = true;
  try {
    await props.save({
      mode: f.mode,
      ...(fixedMargin ? { fixedMargin } : {}),
      leverage,
      takeProfitBps,
      stopLossBps,
      maxLossBps,
    });
    open.value = false;
    pushAlert(t('copyDesk.controls.done'), { status: 'success' });
  } catch (e) {
    failure.value = errorFailure(e);
  } finally {
    saving.value = false;
  }
}
</script>

<template>
  <Dialog v-model:open="open">
    <DialogContent class="max-w-md rounded-xl">
      <DialogHeader>
        <DialogTitle>{{ $t('copyDesk.controls.title', { nickname: wallet.portfolioNickname }) }}</DialogTitle>
        <DialogDescription>{{ $t('copyDesk.controls.description') }}</DialogDescription>
      </DialogHeader>
      <form class="flex flex-col gap-4" @submit.prevent="submit">
        <fieldset class="flex flex-col gap-2">
          <legend class="mb-1 text-sm font-medium">{{ $t('copyDesk.follow.mode') }}</legend>
          <label v-for="m in COPY_MODES" :key="m" class="flex items-center gap-2 text-sm">
            <input v-model="form.mode" type="radio" name="controls-mode" :value="m" />
            {{ $t(`copyDesk.mode.${m}`) }}
          </label>
        </fieldset>
        <div class="grid grid-cols-2 gap-3">
          <div v-if="form.mode === 'fixed_amount'" class="flex flex-col gap-2">
            <Label for="controls-margin">{{ $t('copyDesk.follow.fixedMargin') }}</Label>
            <Input
              id="controls-margin"
              v-model="form.fixedMargin"
              inputmode="decimal"
              class="font-mono tabular-nums"
            />
          </div>
          <div class="flex flex-col gap-2">
            <Label for="controls-leverage">{{ $t('copyDesk.follow.leverage') }}</Label>
            <Input
              id="controls-leverage"
              v-model="form.leverage"
              inputmode="numeric"
              :placeholder="$t('copyDesk.follow.leverageLead')"
              class="font-mono tabular-nums"
            />
          </div>
          <div class="flex flex-col gap-2">
            <Label for="controls-tp">{{ $t('copyDesk.follow.takeProfit') }}</Label>
            <Input
              id="controls-tp"
              v-model="form.takeProfit"
              inputmode="decimal"
              :placeholder="$t('copyDesk.follow.off')"
              class="font-mono tabular-nums"
            />
          </div>
          <div class="flex flex-col gap-2">
            <Label for="controls-sl">{{ $t('copyDesk.follow.stopLoss') }}</Label>
            <Input
              id="controls-sl"
              v-model="form.stopLoss"
              inputmode="decimal"
              :placeholder="$t('copyDesk.follow.off')"
              class="font-mono tabular-nums"
            />
          </div>
          <div class="flex flex-col gap-2">
            <Label for="controls-max-loss">{{ $t('copyDesk.follow.maxLoss') }}</Label>
            <Input
              id="controls-max-loss"
              v-model="form.maxLoss"
              inputmode="decimal"
              :placeholder="$t('copyDesk.follow.off')"
              class="font-mono tabular-nums"
            />
          </div>
        </div>
        <SharedFormError :message="message" />
        <DialogFooter>
          <Button type="button" variant="outline" @click="open = false">{{ $t('copyDesk.cancel') }}</Button>
          <Button type="submit" :disabled="saving">{{ $t('copyDesk.controls.save') }}</Button>
        </DialogFooter>
      </form>
    </DialogContent>
  </Dialog>
</template>
