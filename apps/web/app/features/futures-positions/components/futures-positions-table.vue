<script setup lang="ts">
import { Skeleton } from '~/shared/ui/skeleton';
import { computed, ref } from 'vue';
import { useErrorMessage } from '~/core/api/composables/use-error-message';
import type { FuturesPosition } from '~/core/api/__generated__/member/models';
import EmptyState from '~/shared/components/empty-state.vue';
import SharedFormError from '~/shared/components/form-error.vue';
import { Button } from '~/shared/ui/button';
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '~/shared/ui/table';
import { accountRatioBps } from '../account-ratio';
import type { FuturesPositionsState } from '../composables/use-futures-positions';
import ClosePositionDialog from './close-position-dialog.vue';
import MarginDialog from './margin-dialog.vue';
import MobileCardList from '~/shared/components/mobile-card-list.vue';

/**
 * XUI-14 (XUI-5): the positions tab of the futures screen: one row per open position with size,
 * entry and mark price, liquidation price (RSK-13), margin, unrealized PnL, a "Close at market"
 * button and the add / remove margin dialog. XUI-22: each row also says its margin type (a cross
 * position has no margin dialog, RSK-51), its hedge side (RSK-53) and its ADL queue quintile as
 * five bars (RSK-52), and the cross account's margin ratio shows above the table. Every number is
 * the API's decimal string (XUI-7). Direction, PnL sign and ADL rank are also text, never colour
 * alone. XUI-30: below `sm` each position is a card (symbol, side, PnL, a two-column grid of the
 * figures, the actions as full touch targets); from `sm` up the table.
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

const ratioBps = computed(() =>
  accountRatioBps(props.state.positions.value, props.availableMinor, props.settleScale),
);
const ratioClass = computed(() =>
  ratioBps.value === null
    ? ''
    : ratioBps.value >= 8000
      ? 'text-destructive'
      : ratioBps.value >= 5000
        ? 'text-warning'
        : '',
);
const rowKey = (p: FuturesPosition) => `${p.symbol}:${p.positionSide}`;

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
      <p v-if="ratioBps !== null" class="px-2 py-1 text-xs text-muted-foreground" role="status">
        {{ $t('futuresPositions.accountRatio') }}
        <span class="font-mono font-semibold tabular-nums" :class="ratioClass">{{ ratioBps / 100 }}%</span>
      </p>
      <Skeleton v-if="!state.loaded.value && !state.failure.value" class="h-40 w-full" />
      <EmptyState v-else-if="state.loaded.value && !rows.length" :title="$t('futuresPositions.empty')" />
      <MobileCardList v-else :items="rows" :item-key="(p) => rowKey(p)" boxed data-testid="position-cards">
        <template #default="{ item: p }">
          <div class="flex items-start justify-between gap-2">
            <div class="min-w-0">
              <p class="font-semibold">
                {{ p.symbol }}
                <span class="text-xs font-normal text-muted-foreground"
                  >{{ p.leverage }}× · {{ $t(`futuresPositions.marginType.${p.marginType}`) }}</span
                >
              </p>
              <p class="text-xs font-semibold" :class="directionClass(p.direction)">
                {{ $t(`futuresPositions.direction.${p.direction}`) }}
                <span v-if="p.positionSide !== 'BOTH'" class="font-normal text-muted-foreground">{{
                  $t('futuresPositions.hedgeSide')
                }}</span>
              </p>
            </div>
            <div class="text-right">
              <p class="text-xs text-muted-foreground">{{ $t('futuresPositions.col.pnl') }}</p>
              <p class="num font-semibold" :class="pnlClass(p.unrealizedPnl)">{{ p.unrealizedPnl ?? '—' }}</p>
            </div>
          </div>
          <dl class="grid grid-cols-2 gap-x-3 gap-y-1 text-xs">
            <div class="flex justify-between gap-2">
              <dt class="text-muted-foreground">{{ $t('futuresPositions.col.size') }}</dt>
              <dd class="num">{{ p.quantity }}</dd>
            </div>
            <div class="flex justify-between gap-2">
              <dt class="text-muted-foreground">{{ $t('futuresPositions.col.entry') }}</dt>
              <dd class="num">{{ p.entryPrice ?? '—' }}</dd>
            </div>
            <div class="flex justify-between gap-2">
              <dt class="text-muted-foreground">{{ $t('futuresPositions.col.mark') }}</dt>
              <dd class="num">{{ p.markPrice ?? '—' }}</dd>
            </div>
            <div class="flex justify-between gap-2">
              <dt class="text-muted-foreground">{{ $t('futuresPositions.col.liquidation') }}</dt>
              <dd class="num">{{ p.liquidationPrice ?? '—' }}</dd>
            </div>
            <div class="flex justify-between gap-2">
              <dt class="text-muted-foreground">{{ $t('futuresPositions.col.margin') }}</dt>
              <dd class="num">{{ p.margin }}</dd>
            </div>
            <div class="flex justify-between gap-2">
              <dt class="text-muted-foreground">{{ $t('futuresPositions.col.adl') }}</dt>
              <dd class="num">{{ p.adlQuintile }}/5</dd>
            </div>
          </dl>
          <div class="flex gap-2">
            <Button
              v-if="p.marginType !== 'CROSS'"
              type="button"
              variant="outline"
              class="flex-1"
              @click="askMargin(p)"
              >{{ $t('futuresPositions.margin.action') }}</Button
            >
            <Button type="button" variant="outline" class="flex-1" @click="askClose(p)">{{
              $t('futuresPositions.close.action')
            }}</Button>
          </div>
        </template>
      </MobileCardList>
      <div v-if="rows.length" class="hidden overflow-x-auto sm:block">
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
              <TableHead class="text-center">{{ $t('futuresPositions.col.adl') }}</TableHead>
              <TableHead />
            </TableRow>
          </TableHeader>
          <TableBody>
            <TableRow v-for="p in rows" :key="rowKey(p)">
              <TableCell class="whitespace-nowrap">
                {{ p.symbol }}
                <span class="text-xs text-muted-foreground">{{ p.leverage }}×</span>
                <span class="ml-1 text-xs text-muted-foreground">{{
                  $t(`futuresPositions.marginType.${p.marginType}`)
                }}</span>
              </TableCell>
              <TableCell :class="directionClass(p.direction)">
                {{ $t(`futuresPositions.direction.${p.direction}`) }}
                <span v-if="p.positionSide !== 'BOTH'" class="text-xs text-muted-foreground">{{
                  $t('futuresPositions.hedgeSide')
                }}</span>
              </TableCell>
              <TableCell class="text-right num">{{ p.quantity }}</TableCell>
              <TableCell class="text-right num">{{ p.entryPrice ?? '—' }}</TableCell>
              <TableCell class="max-[760px]:hidden text-right num">{{ p.markPrice ?? '—' }}</TableCell>
              <TableCell class="text-right num">{{ p.liquidationPrice ?? '—' }}</TableCell>
              <TableCell class="max-[760px]:hidden text-right num">{{ p.margin }}</TableCell>
              <TableCell class="text-right num" :class="pnlClass(p.unrealizedPnl)">{{
                p.unrealizedPnl ?? '—'
              }}</TableCell>
              <TableCell class="text-center">
                <span
                  class="inline-flex items-end gap-px"
                  role="img"
                  :aria-label="$t('futuresPositions.adl', { quintile: p.adlQuintile })"
                  :title="$t('futuresPositions.adl', { quintile: p.adlQuintile })"
                >
                  <span
                    v-for="n in 5"
                    :key="n"
                    class="w-1 rounded-sm"
                    :class="
                      n <= p.adlQuintile ? (p.adlQuintile >= 4 ? 'bg-destructive' : 'bg-warning') : 'bg-muted'
                    "
                    :style="{ height: `${4 + n * 2}px` }"
                  />
                </span>
              </TableCell>
              <TableCell class="whitespace-nowrap text-right">
                <Button
                  v-if="p.marginType !== 'CROSS'"
                  type="button"
                  variant="ghost"
                  size="sm"
                  @click="askMargin(p)"
                  >{{ $t('futuresPositions.margin.action') }}</Button
                >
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
