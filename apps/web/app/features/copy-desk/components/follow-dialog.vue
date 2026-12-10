<script setup lang="ts">
import { computed, ref, watch } from 'vue';
import { COPY_MAX_LOSS_BPS } from '@repo/core';
import { navigateTo, useI18n } from '#imports';
import { useErrorMessage } from '~/core/api/composables/use-error-message';
import type { CopyMode, LeadTrader } from '~/core/api/__generated__/member/models';
import { ROUTES } from '~/core/navigation/routes';
import { pushAlert } from '~/core/shell/alerts-store';
import SharedFormError from '~/shared/components/form-error.vue';
import { Button } from '~/shared/ui/button';
import { Checkbox } from '~/shared/ui/checkbox';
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
import { COPY_MODES, parsePercent, percent, usdt } from '../copy-desk-format';
import { useFollow, type FollowForm } from '../composables/use-follow';

/**
 * XUI-19: the follow dialog of a lead trader (CPY-10..CPY-17): mode, amount, controls, the
 * profit share rate and a risk notice that must be ticked before the request is sent.
 */
const props = defineProps<{ trader: LeadTrader }>();
const open = defineModel<boolean>('open', { required: true });

const { t } = useI18n();
const followError = useErrorMessage('copyDesk');
const follow = useFollow();

const blank = (): Omit<FollowForm, 'portfolioId'> => ({
  mode: 'fixed_ratio',
  amount: '',
  fixedMargin: '',
  leverage: '',
  takeProfit: '',
  stopLoss: '',
  maxLoss: '',
  inviteCode: '',
  riskAccepted: false,
});
const form = ref(blank());

watch(open, (isOpen) => {
  if (!isOpen) return;
  form.value = blank();
  follow.failure.value = null;
});

const message = computed(() => followError(follow.failure.value, { min: usdt(props.trader.minCopyAmount) }));
const maxLossBps = computed(() => parsePercent(form.value.maxLoss, COPY_MAX_LOSS_BPS));
const stopHint = computed(() => {
  const amount = form.value.amount.trim();
  if (!maxLossBps.value || !/^\d+(\.\d{1,2})?$/.test(amount)) return '';
  const [whole = '0', frac = ''] = amount.split('.');
  const cents = BigInt(whole) * 100n + BigInt(frac.padEnd(2, '0'));
  const loss = (cents * BigInt(maxLossBps.value)) / 10000n;
  return t('copyDesk.follow.maxLossHint', {
    percent: percent(maxLossBps.value),
    loss: `${loss / 100n}.${String(loss % 100n).padStart(2, '0')}`,
  });
});

async function submit() {
  const refused = await follow.submit({
    ...form.value,
    mode: form.value.mode as CopyMode,
    portfolioId: props.trader.portfolioId,
  });
  if (refused) return;
  open.value = false;
  pushAlert(t('copyDesk.follow.done', { nickname: props.trader.nickname }), { status: 'success' });
  await navigateTo(ROUTES.app.copyMine);
}
</script>

<template>
  <Dialog v-model:open="open">
    <DialogContent class="max-h-[90dvh] max-w-lg overflow-y-auto rounded-xl">
      <DialogHeader>
        <DialogTitle>{{ $t('copyDesk.follow.title', { nickname: trader.nickname }) }}</DialogTitle>
        <DialogDescription>
          {{
            $t('copyDesk.follow.share', {
              rate: percent(trader.profitShareBps),
              min: usdt(trader.minCopyAmount),
            })
          }}
        </DialogDescription>
      </DialogHeader>

      <form class="flex flex-col gap-4" @submit.prevent="submit">
        <fieldset class="flex flex-col gap-2">
          <legend class="mb-1 text-sm font-medium">{{ $t('copyDesk.follow.mode') }}</legend>
          <label v-for="m in COPY_MODES" :key="m" class="flex items-start gap-2 text-sm">
            <input v-model="form.mode" type="radio" name="copy-mode" :value="m" class="mt-1" />
            <span>
              <span class="font-medium">{{ $t(`copyDesk.mode.${m}`) }}</span>
              <span class="block text-xs text-muted-foreground">{{ $t(`copyDesk.mode.${m}Hint`) }}</span>
            </span>
          </label>
        </fieldset>

        <div class="grid grid-cols-2 gap-3">
          <div class="flex flex-col gap-2">
            <Label for="follow-amount">{{ $t('copyDesk.follow.amount') }}</Label>
            <Input
              id="follow-amount"
              v-model="form.amount"
              inputmode="decimal"
              autocomplete="off"
              placeholder="0.00"
              class="font-mono tabular-nums"
            />
          </div>
          <div v-if="form.mode === 'fixed_amount'" class="flex flex-col gap-2">
            <Label for="follow-margin">{{ $t('copyDesk.follow.fixedMargin') }}</Label>
            <Input
              id="follow-margin"
              v-model="form.fixedMargin"
              inputmode="decimal"
              autocomplete="off"
              placeholder="0.00"
              class="font-mono tabular-nums"
            />
          </div>
          <div class="flex flex-col gap-2">
            <Label for="follow-leverage">{{ $t('copyDesk.follow.leverage') }}</Label>
            <Input
              id="follow-leverage"
              v-model="form.leverage"
              inputmode="numeric"
              autocomplete="off"
              :placeholder="$t('copyDesk.follow.leverageLead')"
              class="font-mono tabular-nums"
            />
          </div>
          <div class="flex flex-col gap-2">
            <Label for="follow-tp">{{ $t('copyDesk.follow.takeProfit') }}</Label>
            <Input
              id="follow-tp"
              v-model="form.takeProfit"
              inputmode="decimal"
              autocomplete="off"
              :placeholder="$t('copyDesk.follow.off')"
              class="font-mono tabular-nums"
            />
          </div>
          <div class="flex flex-col gap-2">
            <Label for="follow-sl">{{ $t('copyDesk.follow.stopLoss') }}</Label>
            <Input
              id="follow-sl"
              v-model="form.stopLoss"
              inputmode="decimal"
              autocomplete="off"
              :placeholder="$t('copyDesk.follow.off')"
              class="font-mono tabular-nums"
            />
          </div>
          <div class="flex flex-col gap-2">
            <Label for="follow-max-loss">{{ $t('copyDesk.follow.maxLoss') }}</Label>
            <Input
              id="follow-max-loss"
              v-model="form.maxLoss"
              inputmode="decimal"
              autocomplete="off"
              :placeholder="$t('copyDesk.follow.off')"
              class="font-mono tabular-nums"
            />
          </div>
        </div>
        <p v-if="stopHint" class="text-xs text-muted-foreground">{{ stopHint }}</p>

        <div class="flex flex-col gap-2">
          <Label for="follow-invite">{{ $t('copyDesk.follow.invite') }}</Label>
          <Input id="follow-invite" v-model="form.inviteCode" autocomplete="off" />
        </div>

        <label class="flex items-start gap-2 rounded-lg border bg-muted/40 p-3 text-xs">
          <Checkbox v-model="form.riskAccepted" class="mt-0.5" />
          <span>{{ $t('copyDesk.follow.risk', { rate: percent(trader.profitShareBps) }) }}</span>
        </label>

        <SharedFormError :message="message" />

        <DialogFooter>
          <Button type="button" variant="outline" @click="open = false">{{ $t('copyDesk.cancel') }}</Button>
          <Button type="submit" :disabled="!form.riskAccepted || follow.submitting.value">{{
            $t('copyDesk.follow.submit')
          }}</Button>
        </DialogFooter>
      </form>
    </DialogContent>
  </Dialog>
</template>
