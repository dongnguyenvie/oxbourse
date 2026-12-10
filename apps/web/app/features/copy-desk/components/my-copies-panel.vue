<script setup lang="ts">
import { ref } from 'vue';
import { useErrorMessage } from '~/core/api/composables/use-error-message';
import type { CopyWalletView } from '~/core/api/__generated__/member/models';
import { useFormat } from '~/shared/composables/use-format';
import EmptyState from '~/shared/components/empty-state.vue';
import LoadError from '~/shared/components/load-error.vue';
import { Badge } from '~/shared/ui/badge';
import SharedFormError from '~/shared/components/form-error.vue';
import { Button } from '~/shared/ui/button';
import { Card } from '~/shared/ui/card';
import { Skeleton } from '~/shared/ui/skeleton';
import { percent, trend, usdt } from '../copy-desk-format';
import { stopReasonKey } from '../lead-rules';
import type { MyCopiesState } from '../composables/use-my-copies';
import CopyControlsDialog from './copy-controls-dialog.vue';
import UnfollowDialog from './unfollow-dialog.vue';

/**
 * XUI-20: my copies. One card per copy wallet (CPY-15) with its settings, the profit shares it
 * paid (CPY-45), the mirrored copies of the chosen wallet (CPY-44), the controls and the unfollow.
 */
const props = defineProps<{ state: MyCopiesState }>();
const fmt = useFormat();
const copyError = useErrorMessage('copyDesk');

const controls = ref<CopyWalletView | null>(null);
const controlsOpen = ref(false);
const unfollowing = ref<CopyWalletView | null>(null);
const unfollowOpen = ref(false);

/** The colour class of a signed minor-unit amount (CPY-76). */
const pnlClass = (minor: string | null | undefined) => {
  const t = minor == null ? 'flat' : trend(minor);
  return { 'text-success': t === 'up', 'text-destructive': t === 'down' };
};
const statusTone = (s: string) => (s === 'active' ? 'success' : s === 'stopped' ? 'danger' : 'muted');

function edit(w: CopyWalletView) {
  controls.value = w;
  controlsOpen.value = true;
}
function leave(w: CopyWalletView) {
  unfollowing.value = w;
  unfollowOpen.value = true;
}
const toggleMirrors = (w: CopyWalletView) =>
  props.state.showMirrors(props.state.mirrorsFor.value === w.portfolioId ? null : w.portfolioId);
</script>

<template>
  <LoadError
    v-if="state.failure.value && !state.loaded.value"
    :message="copyError(state.failure.value)"
    @retry="state.refresh"
  />
  <div v-else-if="!state.loaded.value" class="flex flex-col gap-4">
    <Skeleton class="h-40 rounded-xl" />
    <Skeleton class="h-40 rounded-xl" />
  </div>
  <EmptyState
    v-else-if="!state.wallets.value.length"
    :title="$t('copyDesk.mine.empty')"
    :description="$t('copyDesk.mine.emptyHint')"
  />
  <div v-else class="flex flex-col gap-4">
    <Card v-for="w in state.wallets.value" :key="w.id" class="flex flex-col gap-4 p-4">
      <div class="flex flex-wrap items-center gap-3">
        <h2 class="text-lg font-bold">{{ w.portfolioNickname }}</h2>
        <Badge variant="soft" :tone="statusTone(w.status)">{{ $t(`copyDesk.status.${w.status}`) }}</Badge>
        <span v-if="w.stopReason" class="text-xs text-muted-foreground">{{
          $t('copyDesk.mine.stopReason', {
            reason: $t(`copyDesk.stopReason.${stopReasonKey(w.stopReason)}`),
          })
        }}</span>
        <span class="ml-auto text-xs text-muted-foreground">{{
          $t('copyDesk.mine.since', { date: fmt.date(w.createdAt) })
        }}</span>
      </div>
      <dl class="grid grid-cols-2 gap-4 sm:grid-cols-4">
        <div>
          <dt class="text-xs text-muted-foreground">{{ $t('copyDesk.mine.invested') }}</dt>
          <dd class="font-mono font-semibold tabular-nums">{{ usdt(w.invested) }}</dd>
        </div>
        <div>
          <dt class="text-xs text-muted-foreground">{{ $t('copyDesk.mine.equity') }}</dt>
          <dd class="font-mono font-semibold tabular-nums">{{ usdt(w.equity) }}</dd>
        </div>
        <div>
          <dt class="text-xs text-muted-foreground">{{ $t('copyDesk.mine.available') }}</dt>
          <dd class="font-mono font-semibold tabular-nums">{{ usdt(w.available) }}</dd>
        </div>
        <div>
          <dt class="text-xs text-muted-foreground">{{ $t('copyDesk.mine.margin') }}</dt>
          <dd class="font-mono font-semibold tabular-nums">{{ usdt(w.margin) }}</dd>
        </div>
        <div>
          <dt class="text-xs text-muted-foreground">{{ $t('copyDesk.mine.realized') }}</dt>
          <dd class="font-mono font-semibold tabular-nums" :class="pnlClass(w.realizedPnl)">
            {{ w.realizedPnl == null ? '–' : usdt(w.realizedPnl) }}
          </dd>
        </div>
        <div>
          <dt class="text-xs text-muted-foreground">{{ $t('copyDesk.mine.unrealized') }}</dt>
          <dd class="font-mono font-semibold tabular-nums" :class="pnlClass(w.unrealizedPnl)">
            {{ usdt(w.unrealizedPnl) }}
          </dd>
        </div>
        <div>
          <dt class="text-xs text-muted-foreground">{{ $t('copyDesk.mine.roi') }}</dt>
          <dd
            class="font-mono font-semibold tabular-nums"
            :class="pnlClass(w.roiBps == null ? null : String(w.roiBps))"
          >
            {{ w.roiBps == null ? '–' : percent(w.roiBps) + '%' }}
          </dd>
        </div>
        <div>
          <dt class="text-xs text-muted-foreground">{{ $t('copyDesk.mine.sharesPaid') }}</dt>
          <dd class="font-mono font-semibold tabular-nums">{{ usdt(w.profitSharesPaid) }}</dd>
        </div>
      </dl>
      <p class="text-xs text-muted-foreground">
        {{ $t(`copyDesk.mode.${w.mode}`) }}
        · {{ $t('copyDesk.mine.leverage', { value: w.leverage || $t('copyDesk.follow.leverageLead') }) }} ·
        {{
          $t('copyDesk.mine.tp', {
            value: w.takeProfitBps ? percent(w.takeProfitBps) + '%' : $t('copyDesk.follow.off'),
          })
        }}
        ·
        {{
          $t('copyDesk.mine.sl', {
            value: w.stopLossBps ? percent(w.stopLossBps) + '%' : $t('copyDesk.follow.off'),
          })
        }}
        ·
        {{
          $t('copyDesk.mine.maxLoss', {
            value: w.maxLossBps ? percent(w.maxLossBps) + '%' : $t('copyDesk.follow.off'),
          })
        }}
      </p>
      <div class="flex flex-wrap gap-2">
        <Button size="sm" variant="outline" @click="toggleMirrors(w)">{{
          $t('copyDesk.mine.mirrors')
        }}</Button>
        <Button v-if="w.status === 'active'" size="sm" variant="outline" @click="edit(w)">{{
          $t('copyDesk.mine.controls')
        }}</Button>
        <Button v-if="w.status !== 'closed'" size="sm" variant="destructive" @click="leave(w)">{{
          $t('copyDesk.mine.unfollow')
        }}</Button>
      </div>
      <div v-if="state.mirrorsFor.value === w.portfolioId" class="overflow-x-auto">
        <SharedFormError v-if="state.mirrorsFailure.value" :message="copyError(state.mirrorsFailure.value)" />
        <p v-else-if="!state.mirrors.value.length" class="text-sm text-muted-foreground">
          {{ $t('copyDesk.mine.noMirrors') }}
        </p>
        <table v-else class="w-full text-left text-sm">
          <thead class="text-xs text-muted-foreground">
            <tr>
              <th class="py-1 pr-3">{{ $t('copyDesk.mirror.time') }}</th>
              <th class="py-1 pr-3">{{ $t('copyDesk.mirror.symbol') }}</th>
              <th class="py-1 pr-3">{{ $t('copyDesk.mirror.side') }}</th>
              <th class="py-1 pr-3">{{ $t('copyDesk.mirror.quantity') }}</th>
              <th class="py-1">{{ $t('copyDesk.mirror.status') }}</th>
            </tr>
          </thead>
          <tbody>
            <tr v-for="m in state.mirrors.value" :key="m.id" class="border-t">
              <td class="py-1 pr-3">{{ fmt.dateTime(m.createdAt) }}</td>
              <td class="py-1 pr-3 font-mono">{{ m.symbol }}</td>
              <td class="py-1 pr-3">{{ $t(`copyDesk.side.${m.leadSide}`) }}</td>
              <td class="py-1 pr-3 font-mono tabular-nums">
                {{ m.openQuantity ?? m.reduceQuantity ?? '-' }}
              </td>
              <td class="py-1">{{ $t(`copyDesk.mirror.statuses.${m.status}`) }}</td>
            </tr>
          </tbody>
        </table>
        <SharedFormError :message="copyError(state.mirrorsLoadMoreError.value)" />
        <Button
          v-if="state.mirrorsHasMore()"
          size="sm"
          variant="ghost"
          class="mt-2"
          @click="state.showMirrors(w.portfolioId, true)"
          >{{ $t('copyDesk.loadMore') }}</Button
        >
      </div>
    </Card>

    <Card class="flex flex-col gap-2 p-4">
      <h2 class="text-lg font-bold">{{ $t('copyDesk.mine.sharesTitle') }}</h2>
      <p v-if="!state.shares.value.length" class="text-sm text-muted-foreground">
        {{ $t('copyDesk.mine.noShares') }}
      </p>
      <div v-else class="overflow-x-auto">
        <table class="w-full text-left text-sm">
          <thead class="text-xs text-muted-foreground">
            <tr>
              <th class="py-1 pr-3">{{ $t('copyDesk.shares.period') }}</th>
              <th class="py-1 pr-3">{{ $t('copyDesk.shares.lead') }}</th>
              <th class="py-1 pr-3">{{ $t('copyDesk.shares.rate') }}</th>
              <th class="py-1 pr-3">{{ $t('copyDesk.shares.profit') }}</th>
              <th class="py-1">{{ $t('copyDesk.shares.share') }}</th>
            </tr>
          </thead>
          <tbody>
            <tr v-for="s in state.shares.value" :key="s.id" class="border-t">
              <td class="py-1 pr-3">{{ fmt.date(s.createdAt) }}</td>
              <td class="py-1 pr-3">{{ s.portfolioNickname }}</td>
              <td class="py-1 pr-3 font-mono tabular-nums">{{ percent(s.rateBps) }}%</td>
              <td class="py-1 pr-3 font-mono tabular-nums">{{ usdt(s.profit) }}</td>
              <td class="py-1 font-mono tabular-nums">{{ usdt(s.share) }}</td>
            </tr>
          </tbody>
        </table>
      </div>
      <SharedFormError :message="copyError(state.sharesLoadMoreError.value)" />
      <Button
        v-if="state.sharesHasMore()"
        size="sm"
        variant="ghost"
        class="self-start"
        @click="state.moreShares"
        >{{ $t('copyDesk.loadMore') }}</Button
      >
    </Card>
  </div>

  <CopyControlsDialog
    v-if="controls"
    v-model:open="controlsOpen"
    :wallet="controls"
    :save="(b) => state.update(controls!.portfolioId, b)"
  />
  <UnfollowDialog
    v-if="unfollowing"
    v-model:open="unfollowOpen"
    :wallet="unfollowing"
    :unfollow="(c) => state.unfollow(unfollowing!.portfolioId, c)"
  />
</template>
