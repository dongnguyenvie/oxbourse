<script setup lang="ts">
import { computed, ref } from 'vue';
import { useErrorMessage } from '~/core/api/composables/use-error-message';
import type { FuturesPosition } from '~/core/api/__generated__/member/models';
import EmptyState from '~/shared/components/empty-state.vue';
import SharedFormError from '~/shared/components/form-error.vue';
import { Button } from '~/shared/ui/button';
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '~/shared/ui/table';
import type { FuturesPositionsState } from '../composables/use-futures-positions';
import ClosePositionDialog from './close-position-dialog.vue';
import MarginDialog from './margin-dialog.vue';

/**
 * XUI-14 (XUI-5): the positions tab of the futures screen: one row per open position with size,
 * entry and mark price, liquidation price (RSK-13), margin, unrealized PnL, a "Close at market"
 * button and the add / remove margin dialog. Every number is the API's decimal string (XUI-7).
 * Direction and PnL sign are also text, never colour alone.
 */
const props = defineProps<{
  state: FuturesPositionsState;
  /** Symbol to show; every position when absent. */
  symbol?: string;
  settleCode: string;
  settleScale: number;
  /** Available balance of the futures wallet, minor units of the settle asset. */
  availableMinor: bigint;
  signedIn: boolean;
}>();

const futuresError = useErrorMessage('futuresPositions');
const rows = computed(() =>
  props.symbol
    ? props.state.positions.value.filter((p) => p.symbol === props.symbol)
    : props.state.positions.value,
);
const closing = ref<FuturesPosition | null>(null);
const closeOpen = ref(false);
const adjusting = ref<FuturesPosition | null>(null);
const marginOpen = ref(false);

const directionClass = (d: string) => (d === 'LONG' ? 'text-success' : 'text-destructive');
const pnlClass = (v: string | null | undefined) =>
  v?.startsWith('-') ? 'text-destructive' : v && v !== '0' ? 'text-success' : '';

function askClose(p: FuturesPosition) {
  closing.value = p;
  closeOpen.value = true;
}
function askMargin(p: FuturesPosition) {
  adjusting.value = p;
  marginOpen.value = true;
}
</script>

<template>
  <section class="min-w-0" :aria-label="$t('futuresPositions.title')">
    <p v-if="!signedIn" class="py-6 text-center text-sm text-muted-foreground">
      {{ $t('futuresPositions.signIn') }}
    </p>
    <template v-else>
      <SharedFormError :message="futuresError(state.failure.value)" />
      <EmptyState v-if="state.loaded.value && !rows.length" :title="$t('futuresPositions.empty')" />
      <div v-else class="overflow-x-auto">
        <Table>
          <TableHeader>
            <TableRow>
              <TableHead>{{ $t('futuresPositions.col.symbol') }}</TableHead>
              <TableHead>{{ $t('futuresPositions.col.side') }}</TableHead>
              <TableHead class="text-right">{{ $t('futuresPositions.col.size') }}</TableHead>
              <TableHead class="text-right">{{ $t('futuresPositions.col.entry') }}</TableHead>
              <TableHead class="max-[760px]:hidden text-right">{{
                $t('futuresPositions.col.mark')
              }}</TableHead>
              <TableHead class="text-right">{{ $t('futuresPositions.col.liquidation') }}</TableHead>
              <TableHead class="max-[760px]:hidden text-right">{{
                $t('futuresPositions.col.margin')
              }}</TableHead>
              <TableHead class="text-right">{{ $t('futuresPositions.col.pnl') }}</TableHead>
              <TableHead />
            </TableRow>
          </TableHeader>
          <TableBody>
            <TableRow v-for="p in rows" :key="p.symbol">
              <TableCell class="whitespace-nowrap">
                {{ p.symbol }}
                <span class="text-xs text-muted-foreground">{{ p.leverage }}×</span>
              </TableCell>
              <TableCell :class="directionClass(p.direction)">{{
                $t(`futuresPositions.direction.${p.direction}`)
              }}</TableCell>
              <TableCell class="text-right font-mono tabular-nums">{{ p.quantity }}</TableCell>
              <TableCell class="text-right font-mono tabular-nums">{{ p.entryPrice ?? '—' }}</TableCell>
              <TableCell class="max-[760px]:hidden text-right font-mono tabular-nums">{{
                p.markPrice ?? '—'
              }}</TableCell>
              <TableCell class="text-right font-mono tabular-nums">{{ p.liquidationPrice ?? '—' }}</TableCell>
              <TableCell class="max-[760px]:hidden text-right font-mono tabular-nums">{{
                p.margin
              }}</TableCell>
              <TableCell class="text-right font-mono tabular-nums" :class="pnlClass(p.unrealizedPnl)">{{
                p.unrealizedPnl ?? '—'
              }}</TableCell>
              <TableCell class="whitespace-nowrap text-right">
                <Button type="button" variant="ghost" size="sm" @click="askMargin(p)">{{
                  $t('futuresPositions.margin.action')
                }}</Button>
                <Button type="button" variant="outline" size="sm" @click="askClose(p)">{{
                  $t('futuresPositions.close.action')
                }}</Button>
              </TableCell>
            </TableRow>
          </TableBody>
        </Table>
      </div>
    </template>
    <ClosePositionDialog v-model:open="closeOpen" :position="closing" @done="state.refresh()" />
    <MarginDialog
      v-model:open="marginOpen"
      :position="adjusting"
      :settle-code="settleCode"
      :settle-scale="settleScale"
      :available-minor="availableMinor"
      @done="state.refresh()"
    />
  </section>
</template>
