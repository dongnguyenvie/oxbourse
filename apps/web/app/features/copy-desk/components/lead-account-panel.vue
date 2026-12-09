<script setup lang="ts">
import { computed, ref } from 'vue';
import { useI18n } from '#imports';
import { useErrorMessage } from '~/core/api/composables/use-error-message';
import type { LeadPortfolioBalance, LeadPortfolioTransfer } from '~/core/api/__generated__/member/models';
import { pushAlert } from '~/core/shell/alerts-store';
import SharedFormError from '~/shared/components/form-error.vue';
import { useFormat } from '~/shared/composables/use-format';
import { Button } from '~/shared/ui/button';
import { Card } from '~/shared/ui/card';
import { Input } from '~/shared/ui/input';
import { Label } from '~/shared/ui/label';
import { trend, usdt } from '../copy-desk-format';
import type { LeadDeskState } from '../composables/use-lead-desk';

/** XUI-21: the portfolio account (CPY-73): balance, copier count, the funds transfer (CPY-70) and its history. */
const props = defineProps<{
  state: LeadDeskState;
  balance: LeadPortfolioBalance;
  transfers: LeadPortfolioTransfer[];
}>();
const { t } = useI18n();
const fmt = useFormat();
const deskError = useErrorMessage('copyDesk');
const direction = ref<'in' | 'out'>('in');
const amount = ref('');
const message = computed(() => deskError(props.state.actionFailure.value));

async function submit() {
  if (await props.state.transfer(direction.value, amount.value)) {
    amount.value = '';
    pushAlert(t('copyDesk.lead.transferDone'), { status: 'success' });
  }
}
</script>

<template>
  <Card class="flex flex-col gap-4 p-4">
    <h2 class="text-lg font-bold">{{ $t('copyDesk.lead.account') }}</h2>
    <dl class="grid grid-cols-2 gap-4 sm:grid-cols-3 lg:grid-cols-6">
      <div>
        <dt class="text-xs text-muted-foreground">{{ $t('copyDesk.lead.available') }}</dt>
        <dd class="font-mono font-semibold tabular-nums">{{ usdt(balance.available) }}</dd>
      </div>
      <div>
        <dt class="text-xs text-muted-foreground">{{ $t('copyDesk.lead.locked') }}</dt>
        <dd class="font-mono font-semibold tabular-nums">{{ usdt(balance.locked) }}</dd>
      </div>
      <div>
        <dt class="text-xs text-muted-foreground">{{ $t('copyDesk.lead.unrealized') }}</dt>
        <dd
          class="font-mono font-semibold tabular-nums"
          :class="{
            'text-success': trend(balance.unrealizedPnl) === 'up',
            'text-destructive': trend(balance.unrealizedPnl) === 'down',
          }"
        >
          {{ usdt(balance.unrealizedPnl) }}
        </dd>
      </div>
      <div>
        <dt class="text-xs text-muted-foreground">{{ $t('copyDesk.lead.equity') }}</dt>
        <dd class="font-mono font-semibold tabular-nums">{{ usdt(balance.equity) }}</dd>
      </div>
      <div>
        <dt class="text-xs text-muted-foreground">{{ $t('copyDesk.lead.withdrawable') }}</dt>
        <dd class="font-mono font-semibold tabular-nums">{{ usdt(balance.withdrawable) }}</dd>
      </div>
      <div>
        <dt class="text-xs text-muted-foreground">{{ $t('copyDesk.lead.copiers') }}</dt>
        <dd class="font-mono font-semibold tabular-nums">{{ balance.openCopyWallets }}</dd>
      </div>
    </dl>

    <form class="flex flex-wrap items-end gap-3" @submit.prevent="submit">
      <fieldset class="flex gap-3 text-sm">
        <legend class="sr-only">{{ $t('copyDesk.lead.direction') }}</legend>
        <label class="flex items-center gap-1"
          ><input v-model="direction" type="radio" name="transfer-dir" value="in" />{{
            $t('copyDesk.lead.in')
          }}</label
        >
        <label class="flex items-center gap-1"
          ><input v-model="direction" type="radio" name="transfer-dir" value="out" />{{
            $t('copyDesk.lead.out')
          }}</label
        >
      </fieldset>
      <div class="flex flex-col gap-1">
        <Label for="lead-transfer-amount">{{ $t('copyDesk.lead.transferAmount') }}</Label>
        <Input
          id="lead-transfer-amount"
          v-model="amount"
          inputmode="decimal"
          autocomplete="off"
          placeholder="0.00"
          class="w-40 font-mono tabular-nums"
        />
      </div>
      <Button type="submit" :disabled="state.busy.value || amount.trim() === ''">{{
        $t('copyDesk.lead.transfer')
      }}</Button>
    </form>
    <SharedFormError :message="message" />

    <div v-if="transfers.length" class="overflow-x-auto">
      <table class="w-full text-left text-sm">
        <thead class="text-xs text-muted-foreground">
          <tr>
            <th class="py-1 pr-3">{{ $t('copyDesk.mirror.time') }}</th>
            <th class="py-1 pr-3">{{ $t('copyDesk.lead.direction') }}</th>
            <th class="py-1">{{ $t('copyDesk.lead.transferAmount') }}</th>
          </tr>
        </thead>
        <tbody>
          <tr v-for="tr in transfers" :key="tr.id" class="border-t">
            <td class="py-1 pr-3">{{ fmt.dateTime(tr.createdAt) }}</td>
            <td class="py-1 pr-3">{{ $t(`copyDesk.lead.${tr.direction}`) }}</td>
            <td class="py-1 font-mono tabular-nums">{{ usdt(tr.amount) }}</td>
          </tr>
        </tbody>
      </table>
    </div>
  </Card>
</template>
