<script setup lang="ts">
import { Skeleton } from '~/shared/ui/skeleton';
import { computed, ref } from 'vue';
import { useI18n } from '#imports';
import { useErrorMessage } from '~/core/api/composables/use-error-message';
import { pushAlert } from '~/core/shell/alerts-store';
import EmptyState from '~/shared/components/empty-state.vue';
import SharedFormError from '~/shared/components/form-error.vue';
import { useFormat } from '~/shared/composables/use-format';
import { Button } from '~/shared/ui/button';
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '~/shared/ui/table';
import type { FuturesOpenOrdersState } from '../composables/use-futures-open-orders';
import { isCancellable } from '../futures-rules';
import MobileCardList from '~/shared/components/mobile-card-list.vue';

/**
 * XUI-23: the open orders tab of the futures screen, with cancel and cancel all as on spot. An
 * order waiting for its trigger shows its stop price; the side is text, never colour alone.
 */
const props = defineProps<{ orders: FuturesOpenOrdersState }>();

const { t } = useI18n();
const fmt = useFormat();
const futuresError = useErrorMessage('futuresTrade');
const cancelError = ref<string | null>(null);
const loadError = computed(() => futuresError(props.orders.failure.value));

async function cancel(orderId: string) {
  cancelError.value = null;
  const failure = await props.orders.cancel(orderId);
  if (failure) cancelError.value = futuresError(failure);
  else pushAlert(t('futuresTrade.orders.cancelled'), { status: 'success' });
}

async function cancelAll() {
  cancelError.value = null;
  const failure = await props.orders.cancelAll();
  if (failure) cancelError.value = futuresError(failure);
  else pushAlert(t('futuresTrade.orders.cancelledAll'), { status: 'success' });
}
</script>

<template>
  <section class="flex min-w-0 flex-col gap-2" :aria-label="$t('futuresTrade.orders.title')">
    <SharedFormError :message="cancelError ?? loadError" />
    <Skeleton v-if="!orders.loaded.value && !loadError" class="h-40 w-full" />
    <EmptyState
      v-else-if="orders.loaded.value && !orders.rows.value.length"
      :title="$t('futuresTrade.orders.empty')"
    />
    <template v-else>
      <div class="flex justify-end">
        <Button
          v-if="orders.rows.value.length"
          type="button"
          variant="outline"
          size="sm"
          :disabled="orders.cancelling.value !== null"
          @click="cancelAll"
        >
          {{ $t('futuresTrade.orders.cancelAll') }}
        </Button>
      </div>
      <!-- XUI-30: a card per order below `sm`, the table from `sm` up. -->
      <MobileCardList
        class="text-xs"
        :items="orders.rows.value"
        :item-key="(o) => o.orderId"
        data-testid="order-cards"
      >
        <template #default="{ item: o }">
          <p>
            <span class="font-semibold" :class="o.side === 'BUY' ? 'text-success' : 'text-destructive'">{{
              $t(`futuresTrade.form.side.${o.side}`)
            }}</span>
            {{ $t(`futuresTrade.orders.types.${o.type}`) }}
            <span v-if="o.reduceOnly || o.closePosition" class="text-muted-foreground">
              · {{ $t('futuresTrade.form.reduceOnly') }}
            </span>
          </p>
          <p class="num">
            {{ o.closePosition ? $t('futuresTrade.orders.wholePosition') : o.quantity }}
            <span class="text-muted-foreground">@</span> {{ o.price ?? o.stopPrice ?? '—' }}
          </p>
          <p class="text-muted-foreground">
            {{ fmt.dateTime(o.createdAt) }} · {{ $t(`futuresTrade.orders.statuses.${o.status}`) }}
          </p>
        </template>
        <template #action="{ item: o }">
          <Button
            v-if="isCancellable(o.status)"
            type="button"
            variant="outline"
            size="sm"
            class="shrink-0"
            :disabled="orders.cancelling.value !== null"
            :aria-label="
              $t('futuresTrade.orders.cancelOrder', {
                side: $t(`futuresTrade.form.side.${o.side}`),
                symbol: o.symbol,
                quantity: o.quantity,
              })
            "
            @click="cancel(o.orderId)"
          >
            {{ $t('futuresTrade.orders.cancel') }}
          </Button>
        </template>
      </MobileCardList>
      <div class="hidden overflow-x-auto sm:block">
        <Table>
          <TableHeader>
            <TableRow>
              <TableHead>{{ $t('futuresTrade.orders.time') }}</TableHead>
              <TableHead>{{ $t('futuresTrade.orders.side') }}</TableHead>
              <TableHead>{{ $t('futuresTrade.orders.type') }}</TableHead>
              <TableHead class="text-right">{{ $t('futuresTrade.orders.price') }}</TableHead>
              <TableHead class="text-right">{{ $t('futuresTrade.orders.stopPrice') }}</TableHead>
              <TableHead class="text-right">{{ $t('futuresTrade.orders.quantity') }}</TableHead>
              <TableHead class="max-[760px]:hidden text-right">{{
                $t('futuresTrade.orders.filled')
              }}</TableHead>
              <TableHead class="max-[760px]:hidden">{{ $t('futuresTrade.orders.status') }}</TableHead>
              <TableHead />
            </TableRow>
          </TableHeader>
          <TableBody>
            <TableRow v-for="o in orders.rows.value" :key="o.orderId">
              <TableCell class="whitespace-nowrap">{{ fmt.dateTime(o.createdAt) }}</TableCell>
              <TableCell :class="o.side === 'BUY' ? 'text-success' : 'text-destructive'">
                {{ $t(`futuresTrade.form.side.${o.side}`) }}
              </TableCell>
              <TableCell>
                {{ $t(`futuresTrade.orders.types.${o.type}`) }}
                <span v-if="o.reduceOnly || o.closePosition" class="text-xs text-muted-foreground">
                  · {{ $t('futuresTrade.form.reduceOnly') }}
                </span>
              </TableCell>
              <TableCell class="text-right num">{{ o.price ?? '—' }}</TableCell>
              <TableCell class="text-right num">{{ o.stopPrice ?? '—' }}</TableCell>
              <TableCell class="text-right num">
                {{ o.closePosition ? $t('futuresTrade.orders.wholePosition') : o.quantity }}
              </TableCell>
              <TableCell class="max-[760px]:hidden text-right num">{{ o.executedQuantity }}</TableCell>
              <TableCell class="max-[760px]:hidden">
                {{ $t(`futuresTrade.orders.statuses.${o.status}`) }}
              </TableCell>
              <TableCell class="text-right">
                <Button
                  v-if="isCancellable(o.status)"
                  type="button"
                  variant="ghost"
                  size="sm"
                  :disabled="orders.cancelling.value !== null"
                  :aria-label="
                    $t('futuresTrade.orders.cancelOrder', {
                      side: $t(`futuresTrade.form.side.${o.side}`),
                      symbol: o.symbol,
                      quantity: o.quantity,
                    })
                  "
                  @click="cancel(o.orderId)"
                >
                  {{ $t('futuresTrade.orders.cancel') }}
                </Button>
              </TableCell>
            </TableRow>
          </TableBody>
        </Table>
      </div>
      <Button v-if="orders.cursor.value" type="button" variant="ghost" size="sm" @click="orders.loadMore()">
        {{ $t('futuresTrade.orders.more') }}
      </Button>
    </template>
  </section>
</template>
