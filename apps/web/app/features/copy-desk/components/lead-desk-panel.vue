<script setup lang="ts">
import { computed } from 'vue';
import { useErrorMessage } from '~/core/api/composables/use-error-message';
import LoadError from '~/shared/components/load-error.vue';
import { useFormat } from '~/shared/composables/use-format';
import { Badge } from '~/shared/ui/badge';
import { Card } from '~/shared/ui/card';
import { Skeleton } from '~/shared/ui/skeleton';
import { percent, usdt } from '../copy-desk-format';
import type { LeadDeskState } from '../composables/use-lead-desk';
import LeadAccountPanel from './lead-account-panel.vue';
import LeadApplyForm from './lead-apply-form.vue';
import LeadTradingPanel from './lead-trading-panel.vue';

/**
 * XUI-21: the lead dashboard. Before approval the application status with the staff reason (CPY-5,
 * CPY-52); after it the portfolio, its account, its trading and the shares earned (CPY-45).
 * Copiers show as a count only (CPY-4).
 */
const props = defineProps<{ state: LeadDeskState }>();
const fmt = useFormat();
const deskError = useErrorMessage('copyDesk');

const earned = computed(() =>
  props.state.shares.value.reduce((sum, s) => sum + BigInt(s.share), 0n).toString(),
);
</script>

<template>
  <LoadError
    v-if="state.failure.value && !state.loaded.value"
    :message="deskError(state.failure.value)"
    @retry="state.refresh"
  />
  <div v-else-if="!state.loaded.value" class="flex flex-col gap-4">
    <Skeleton class="h-32 rounded-xl" />
    <Skeleton class="h-32 rounded-xl" />
  </div>
  <div v-else-if="state.portfolio.value" class="flex flex-col gap-4">
    <Card class="flex flex-wrap items-center gap-3 p-4">
      <h2 class="text-lg font-bold">{{ state.portfolio.value.nickname }}</h2>
      <Badge variant="soft" :tone="state.portfolio.value.status === 'active' ? 'success' : 'danger'">{{
        $t(`copyDesk.portfolioStatus.${state.portfolio.value.status}`)
      }}</Badge>
      <span class="text-sm text-muted-foreground">{{
        $t('copyDesk.lead.rate', { rate: percent(state.portfolio.value.profitShareBps) })
      }}</span>
      <p
        v-if="state.portfolio.value.moderationReason"
        class="w-full rounded-lg border bg-muted/40 p-3 text-sm"
      >
        <span class="font-medium">{{ $t('copyDesk.lead.reason') }}</span>
        {{ state.portfolio.value.moderationReason }}
      </p>
    </Card>
    <LeadAccountPanel
      v-if="state.balance.value"
      :state="state"
      :balance="state.balance.value"
      :transfers="state.transfers.value"
    />
    <LeadTradingPanel :state="state" :suspended="state.portfolio.value.status === 'suspended'" />
    <Card class="flex flex-col gap-2 p-4">
      <div class="flex items-baseline justify-between">
        <h2 class="text-lg font-bold">{{ $t('copyDesk.lead.sharesTitle') }}</h2>
        <span class="font-mono font-semibold tabular-nums">{{
          $t('copyDesk.lead.earned', { amount: usdt(earned) })
        }}</span>
      </div>
      <p v-if="!state.shares.value.length" class="text-sm text-muted-foreground">
        {{ $t('copyDesk.lead.noShares') }}
      </p>
      <div v-else class="overflow-x-auto">
        <table class="w-full text-left text-sm">
          <thead class="text-xs text-muted-foreground">
            <tr>
              <th class="py-1 pr-3">{{ $t('copyDesk.shares.period') }}</th>
              <th class="py-1 pr-3">{{ $t('copyDesk.shares.rate') }}</th>
              <th class="py-1 pr-3">{{ $t('copyDesk.shares.profit') }}</th>
              <th class="py-1">{{ $t('copyDesk.shares.share') }}</th>
            </tr>
          </thead>
          <tbody>
            <tr v-for="s in state.shares.value" :key="s.id" class="border-t">
              <td class="py-1 pr-3">{{ fmt.date(s.createdAt) }}</td>
              <td class="py-1 pr-3 font-mono tabular-nums">{{ percent(s.rateBps) }}%</td>
              <td class="py-1 pr-3 font-mono tabular-nums">{{ usdt(s.profit) }}</td>
              <td class="py-1 font-mono tabular-nums">{{ usdt(s.share) }}</td>
            </tr>
          </tbody>
        </table>
      </div>
    </Card>
  </div>
  <div v-else class="flex flex-col gap-4">
    <Card v-if="state.application.value" class="flex flex-col gap-2 p-4">
      <div class="flex items-center gap-3">
        <h2 class="text-lg font-bold">{{ state.application.value.nickname }}</h2>
        <Badge
          variant="soft"
          :tone="
            state.application.value.status === 'approved'
              ? 'success'
              : state.application.value.status === 'rejected'
                ? 'danger'
                : 'warning'
          "
          >{{ $t(`copyDesk.applicationStatus.${state.application.value.status}`) }}</Badge
        >
      </div>
      <p class="text-xs text-muted-foreground">
        {{ $t('copyDesk.lead.applied', { date: fmt.date(state.application.value.createdAt) }) }}
      </p>
      <p v-if="state.application.value.reason" class="rounded-lg border bg-muted/40 p-3 text-sm">
        <span class="font-medium">{{ $t('copyDesk.lead.reason') }}</span>
        {{ state.application.value.reason }}
      </p>
    </Card>
    <!-- A member who never applied, or whose last application was rejected, can apply (CPY-6). -->
    <LeadApplyForm
      v-if="!state.application.value || state.application.value.status === 'rejected'"
      @applied="state.refresh"
    />
  </div>
</template>
