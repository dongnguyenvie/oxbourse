<script setup lang="ts">
import { computed, ref } from 'vue';
import { useI18n } from '#imports';
import { useErrorMessage } from '~/core/api/composables/use-error-message';
import { pushAlert } from '~/core/shell/alerts-store';
import EmptyState from '~/shared/components/empty-state.vue';
import SharedFormError from '~/shared/components/form-error.vue';
import { useFormat } from '~/shared/composables/use-format';
import { Button } from '~/shared/ui/button';
import { Card } from '~/shared/ui/card';
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '~/shared/ui/table';
import { Tabs, TabsContent, TabsList, TabsTrigger } from '~/shared/ui/tabs';
import type { SpotOrdersState } from '../composables/use-spot-orders';
import type { TradeBalanceRow } from '../spot-trade-types';

/**
 * XUI-4: the tabs under the chart (mockup): open orders with cancel, order history, trade history
 * and the spot balances of the market's two assets. Tables scroll sideways in their own wrapper
 * and hide secondary columns on phones. Colours never carry the side alone: it is also text.
 */
const props = defineProps<{
  orders: SpotOrdersState;
  balances: TradeBalanceRow[];
  /** Asset id to code, so a fee shows with its asset (SPT-8). */
  assetCodes: Record<string, string>;
  signedIn: boolean;
}>();

const { t } = useI18n();
const fmt = useFormat();
const spotError = useErrorMessage('spotTrade');
const tab = ref('open');
const cancelError = ref<string | null>(null);

const loadError = computed(() => spotError(props.orders.failure.value));
const sideClass = (side: string) => (side === 'BUY' ? 'text-success' : 'text-destructive');
const cancellable = (status: string) => ['PENDING', 'NEW', 'PARTIALLY_FILLED'].includes(status);

async function cancel(orderId: string) {
  cancelError.value = null;
  const failure = await props.orders.cancel(orderId);
  if (failure) cancelError.value = spotError(failure);
  else pushAlert(t('spotTrade.orders.cancelled'), { status: 'success' });
}

async function cancelAll() {
  cancelError.value = null;
  const failure = await props.orders.cancelAll();
  if (failure) cancelError.value = spotError(failure);
  else pushAlert(t('spotTrade.orders.cancelledAll'), { status: 'success' });
}
</script>

<template>
  <Card class="flex min-w-0 flex-col gap-2 p-3" :aria-label="$t('spotTrade.orders.title')">
    <Tabs v-model="tab">
      <div class="flex flex-wrap items-center justify-between gap-2">
        <TabsList class="max-w-full overflow-x-auto">
          <TabsTrigger value="open">{{ $t('spotTrade.orders.open') }}</TabsTrigger>
          <TabsTrigger value="history">{{ $t('spotTrade.orders.history') }}</TabsTrigger>
          <TabsTrigger value="trades">{{ $t('spotTrade.orders.trades') }}</TabsTrigger>
          <TabsTrigger value="balances">{{ $t('spotTrade.orders.balances') }}</TabsTrigger>
        </TabsList>
        <Button
          v-if="tab === 'open' && orders.open.value.rows.length"
          type="button"
          variant="outline"
          size="sm"
          :disabled="orders.cancelling.value !== null"
          @click="cancelAll"
        >
          {{ $t('spotTrade.orders.cancelAll') }}
        </Button>
      </div>

      <p v-if="!signedIn" class="py-6 text-center text-sm text-muted-foreground">
        {{ $t('spotTrade.orders.signIn') }}
      </p>
      <template v-else>
        <SharedFormError :message="cancelError ?? loadError" />

        <TabsContent value="open">
          <EmptyState
            v-if="orders.loaded.value && !orders.open.value.rows.length"
            :title="$t('spotTrade.orders.emptyOpen')"
          />
          <ul v-else class="flex flex-col sm:hidden" data-testid="open-cards">
            <li
              v-for="o in orders.open.value.rows"
              :key="o.orderId"
              class="flex items-center justify-between gap-3 border-t border-border py-2 text-xs first:border-t-0"
            >
              <div class="flex min-w-0 flex-col gap-0.5">
                <p>
                  <span class="font-semibold" :class="sideClass(o.side)">{{
                    $t(`spotTrade.form.side.${o.side}`)
                  }}</span>
                  {{ $t(`spotTrade.form.kind.${o.type}`) }}
                  <span class="text-muted-foreground"
                    >· {{ $t(`spotTrade.orders.statuses.${o.status}`) }}</span
                  >
                </p>
                <p class="num">
                  {{ o.quantity ?? o.quoteQuantity ?? '—' }} <span class="text-muted-foreground">@</span>
                  {{ o.price ?? '—' }}
                  <span class="text-muted-foreground"
                    >({{ $t('spotTrade.orders.filled') }} {{ o.executedQuantity }})</span
                  >
                </p>
                <p class="text-muted-foreground">{{ fmt.dateTime(o.createdAt) }}</p>
              </div>
              <Button
                v-if="cancellable(o.status)"
                type="button"
                variant="outline"
                size="sm"
                class="shrink-0"
                :disabled="orders.cancelling.value !== null"
                :aria-label="
                  $t('spotTrade.orders.cancelOrder', {
                    side: $t(`spotTrade.form.side.${o.side}`),
                    symbol: o.symbol,
                    quantity: o.quantity ?? o.quoteQuantity ?? '',
                  })
                "
                @click="cancel(o.orderId)"
              >
                {{ $t('spotTrade.orders.cancel') }}
              </Button>
            </li>
          </ul>
          <div
            v-if="orders.loaded.value ? orders.open.value.rows.length : true"
            class="hidden overflow-x-auto sm:block"
          >
            <Table>
              <TableHeader>
                <TableRow>
                  <TableHead>{{ $t('spotTrade.orders.time') }}</TableHead>
                  <TableHead>{{ $t('spotTrade.orders.side') }}</TableHead>
                  <TableHead class="max-[760px]:hidden">{{ $t('spotTrade.orders.type') }}</TableHead>
                  <TableHead class="text-right">{{ $t('spotTrade.orders.price') }}</TableHead>
                  <TableHead class="text-right">{{ $t('spotTrade.orders.quantity') }}</TableHead>
                  <TableHead class="max-[760px]:hidden text-right">{{
                    $t('spotTrade.orders.filled')
                  }}</TableHead>
                  <TableHead class="max-[760px]:hidden">{{ $t('spotTrade.orders.status') }}</TableHead>
                  <TableHead />
                </TableRow>
              </TableHeader>
              <TableBody>
                <TableRow v-for="o in orders.open.value.rows" :key="o.orderId">
                  <TableCell class="whitespace-nowrap">{{ fmt.dateTime(o.createdAt) }}</TableCell>
                  <TableCell :class="sideClass(o.side)">{{ $t(`spotTrade.form.side.${o.side}`) }}</TableCell>
                  <TableCell class="max-[760px]:hidden">{{ $t(`spotTrade.form.kind.${o.type}`) }}</TableCell>
                  <TableCell class="text-right num">{{ o.price ?? '—' }}</TableCell>
                  <TableCell class="text-right num">
                    {{ o.quantity ?? o.quoteQuantity ?? '—' }}
                  </TableCell>
                  <TableCell class="max-[760px]:hidden text-right num">{{ o.executedQuantity }}</TableCell>
                  <TableCell class="max-[760px]:hidden">{{
                    $t(`spotTrade.orders.statuses.${o.status}`)
                  }}</TableCell>
                  <TableCell class="text-right">
                    <Button
                      v-if="cancellable(o.status)"
                      type="button"
                      variant="ghost"
                      size="sm"
                      :disabled="orders.cancelling.value !== null"
                      :aria-label="
                        $t('spotTrade.orders.cancelOrder', {
                          side: $t(`spotTrade.form.side.${o.side}`),
                          symbol: o.symbol,
                          quantity: o.quantity ?? o.quoteQuantity ?? '',
                        })
                      "
                      @click="cancel(o.orderId)"
                    >
                      {{ $t('spotTrade.orders.cancel') }}
                    </Button>
                  </TableCell>
                </TableRow>
              </TableBody>
            </Table>
          </div>
          <Button
            v-if="orders.open.value.hasMore"
            type="button"
            variant="ghost"
            size="sm"
            @click="orders.loadMore('open')"
          >
            {{ $t('spotTrade.orders.more') }}
          </Button>
        </TabsContent>

        <TabsContent value="history">
          <EmptyState
            v-if="orders.loaded.value && !orders.history.value.rows.length"
            :title="$t('spotTrade.orders.emptyHistory')"
          />
          <ul v-else class="flex flex-col sm:hidden" data-testid="history-cards">
            <li
              v-for="o in orders.history.value.rows"
              :key="o.orderId"
              class="flex items-center justify-between gap-3 border-t border-border py-2 text-xs first:border-t-0"
            >
              <div class="flex min-w-0 flex-col gap-0.5">
                <p>
                  <span class="font-semibold" :class="sideClass(o.side)">{{
                    $t(`spotTrade.form.side.${o.side}`)
                  }}</span>
                  {{ $t(`spotTrade.form.kind.${o.type}`) }}
                  <span class="text-muted-foreground"
                    >· {{ $t(`spotTrade.orders.statuses.${o.status}`) }}</span
                  >
                </p>
                <p class="num">
                  {{ o.quantity ?? o.quoteQuantity ?? '—' }} <span class="text-muted-foreground">@</span>
                  {{ o.price ?? '—' }}
                  <span class="text-muted-foreground"
                    >({{ $t('spotTrade.orders.filled') }} {{ o.executedQuantity }})</span
                  >
                </p>
                <p class="text-muted-foreground">{{ fmt.dateTime(o.createdAt) }}</p>
              </div>
            </li>
          </ul>
          <div
            v-if="orders.loaded.value ? orders.history.value.rows.length : true"
            class="hidden overflow-x-auto sm:block"
          >
            <Table>
              <TableHeader>
                <TableRow>
                  <TableHead>{{ $t('spotTrade.orders.time') }}</TableHead>
                  <TableHead>{{ $t('spotTrade.orders.side') }}</TableHead>
                  <TableHead class="max-[760px]:hidden">{{ $t('spotTrade.orders.type') }}</TableHead>
                  <TableHead class="text-right">{{ $t('spotTrade.orders.price') }}</TableHead>
                  <TableHead class="text-right">{{ $t('spotTrade.orders.quantity') }}</TableHead>
                  <TableHead class="max-[760px]:hidden text-right">{{
                    $t('spotTrade.orders.filled')
                  }}</TableHead>
                  <TableHead>{{ $t('spotTrade.orders.status') }}</TableHead>
                </TableRow>
              </TableHeader>
              <TableBody>
                <TableRow v-for="o in orders.history.value.rows" :key="o.orderId">
                  <TableCell class="whitespace-nowrap">{{ fmt.dateTime(o.createdAt) }}</TableCell>
                  <TableCell :class="sideClass(o.side)">{{ $t(`spotTrade.form.side.${o.side}`) }}</TableCell>
                  <TableCell class="max-[760px]:hidden">{{ $t(`spotTrade.form.kind.${o.type}`) }}</TableCell>
                  <TableCell class="text-right num">{{ o.price ?? '—' }}</TableCell>
                  <TableCell class="text-right num">
                    {{ o.quantity ?? o.quoteQuantity ?? '—' }}
                  </TableCell>
                  <TableCell class="max-[760px]:hidden text-right num">{{ o.executedQuantity }}</TableCell>
                  <TableCell>{{ $t(`spotTrade.orders.statuses.${o.status}`) }}</TableCell>
                </TableRow>
              </TableBody>
            </Table>
          </div>
          <Button
            v-if="orders.history.value.hasMore"
            type="button"
            variant="ghost"
            size="sm"
            @click="orders.loadMore('history')"
          >
            {{ $t('spotTrade.orders.more') }}
          </Button>
        </TabsContent>

        <TabsContent value="trades">
          <EmptyState
            v-if="orders.loaded.value && !orders.trades.value.rows.length"
            :title="$t('spotTrade.orders.emptyTrades')"
          />
          <ul v-else class="flex flex-col sm:hidden" data-testid="trade-cards">
            <li
              v-for="tr in orders.trades.value.rows"
              :key="tr.id"
              class="flex flex-col gap-0.5 border-t border-border py-2 text-xs first:border-t-0"
            >
              <p class="flex justify-between gap-2">
                <span>
                  <span class="font-semibold" :class="sideClass(tr.side)">{{
                    $t(`spotTrade.form.side.${tr.side}`)
                  }}</span>
                  <span class="num"> {{ tr.quantity }}</span>
                  <span class="text-muted-foreground"> @</span>
                  <span class="num"> {{ tr.price }}</span>
                </span>
                <span class="text-muted-foreground">{{
                  tr.isMaker ? $t('spotTrade.orders.maker') : $t('spotTrade.orders.taker')
                }}</span>
              </p>
              <p class="flex justify-between gap-2 text-muted-foreground">
                <span>{{ fmt.dateTime(tr.createdAt) }}</span>
                <span class="num"
                  >{{ $t('spotTrade.orders.fee') }}
                  {{ `${tr.fee} ${assetCodes[tr.feeAssetId] ?? ''}`.trim() }}</span
                >
              </p>
            </li>
          </ul>
          <div
            v-if="orders.loaded.value ? orders.trades.value.rows.length : true"
            class="hidden overflow-x-auto sm:block"
          >
            <Table>
              <TableHeader>
                <TableRow>
                  <TableHead>{{ $t('spotTrade.orders.time') }}</TableHead>
                  <TableHead>{{ $t('spotTrade.orders.side') }}</TableHead>
                  <TableHead class="text-right">{{ $t('spotTrade.orders.price') }}</TableHead>
                  <TableHead class="text-right">{{ $t('spotTrade.orders.quantity') }}</TableHead>
                  <TableHead class="max-[760px]:hidden text-right">{{
                    $t('spotTrade.orders.total')
                  }}</TableHead>
                  <TableHead class="max-[760px]:hidden text-right">{{
                    $t('spotTrade.orders.fee')
                  }}</TableHead>
                  <TableHead class="max-[760px]:hidden">{{ $t('spotTrade.orders.role') }}</TableHead>
                </TableRow>
              </TableHeader>
              <TableBody>
                <TableRow v-for="tr in orders.trades.value.rows" :key="tr.id">
                  <TableCell class="whitespace-nowrap">{{ fmt.dateTime(tr.createdAt) }}</TableCell>
                  <TableCell :class="sideClass(tr.side)">{{
                    $t(`spotTrade.form.side.${tr.side}`)
                  }}</TableCell>
                  <TableCell class="text-right num">{{ tr.price }}</TableCell>
                  <TableCell class="text-right num">{{ tr.quantity }}</TableCell>
                  <TableCell class="max-[760px]:hidden text-right num">{{ tr.quoteQuantity }}</TableCell>
                  <TableCell class="max-[760px]:hidden text-right num">{{
                    `${tr.fee} ${assetCodes[tr.feeAssetId] ?? ''}`.trim()
                  }}</TableCell>
                  <TableCell class="max-[760px]:hidden">
                    {{ tr.isMaker ? $t('spotTrade.orders.maker') : $t('spotTrade.orders.taker') }}
                  </TableCell>
                </TableRow>
              </TableBody>
            </Table>
          </div>
          <Button
            v-if="orders.trades.value.hasMore"
            type="button"
            variant="ghost"
            size="sm"
            @click="orders.loadMore('trades')"
          >
            {{ $t('spotTrade.orders.more') }}
          </Button>
        </TabsContent>

        <TabsContent value="balances">
          <div class="overflow-x-auto">
            <Table class="table-fixed">
              <TableHeader>
                <TableRow>
                  <TableHead>{{ $t('spotTrade.orders.asset') }}</TableHead>
                  <TableHead class="text-right">{{ $t('spotTrade.orders.available') }}</TableHead>
                  <TableHead class="text-right">{{ $t('spotTrade.orders.locked') }}</TableHead>
                </TableRow>
              </TableHeader>
              <TableBody>
                <TableRow v-for="b in balances" :key="b.code">
                  <TableCell>{{ b.code }}</TableCell>
                  <TableCell class="text-right num">{{ b.available }}</TableCell>
                  <TableCell class="text-right num">{{ b.locked }}</TableCell>
                </TableRow>
              </TableBody>
            </Table>
          </div>
        </TabsContent>
      </template>
    </Tabs>
  </Card>
</template>
