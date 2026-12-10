<script setup lang="ts">
import { computed, ref } from 'vue';
import { useErrorMessage } from '~/core/api/composables/use-error-message';
import SharedFormError from '~/shared/components/form-error.vue';
import { Button } from '~/shared/ui/button';
import { Card } from '~/shared/ui/card';
import { Input } from '~/shared/ui/input';
import { Label } from '~/shared/ui/label';
import { Checkbox } from '~/shared/ui/checkbox';
import { decimalTrend } from '../lead-rules';
import type { LeadDeskState, OrderForm } from '../composables/use-lead-desk';

/**
 * XUI-21: trade the portfolio account (CPY-72): the order form, the open orders with cancel,
 * and the positions with close. A suspended portfolio only reduces (CPY-75).
 */
const props = defineProps<{ state: LeadDeskState; suspended: boolean }>();
const deskError = useErrorMessage('copyDesk');
const form = ref<OrderForm>({
  symbol: 'BTCUSDT',
  side: 'BUY',
  type: 'MARKET',
  quantity: '',
  price: '',
  reduceOnly: false,
});
const message = computed(() => deskError(props.state.actionFailure.value));

async function submit() {
  const refused = await props.state.placeOrder({
    ...form.value,
    reduceOnly: form.value.reduceOnly || props.suspended,
  });
  if (!refused) form.value.quantity = '';
}
</script>

<template>
  <Card class="flex flex-col gap-4 p-4">
    <h2 class="text-lg font-bold">{{ $t('copyDesk.lead.trade') }}</h2>
    <p v-if="suspended" class="text-sm text-muted-foreground">{{ $t('copyDesk.lead.reduceOnlyNote') }}</p>
    <form class="grid grid-cols-2 gap-3 sm:grid-cols-5" @submit.prevent="submit">
      <div class="flex flex-col gap-1">
        <Label for="order-symbol">{{ $t('copyDesk.mirror.symbol') }}</Label>
        <Input id="order-symbol" v-model="form.symbol" autocomplete="off" class="font-mono uppercase" />
      </div>
      <div class="flex flex-col gap-1">
        <Label for="order-side">{{ $t('copyDesk.mirror.side') }}</Label>
        <select id="order-side" v-model="form.side" class="h-9 rounded-md border bg-background px-2 text-sm">
          <option value="BUY">{{ $t('copyDesk.side.buy') }}</option>
          <option value="SELL">{{ $t('copyDesk.side.sell') }}</option>
        </select>
      </div>
      <div class="flex flex-col gap-1">
        <Label for="order-type">{{ $t('copyDesk.lead.type') }}</Label>
        <select id="order-type" v-model="form.type" class="h-9 rounded-md border bg-background px-2 text-sm">
          <option value="MARKET">{{ $t('copyDesk.lead.market') }}</option>
          <option value="LIMIT">{{ $t('copyDesk.lead.limit') }}</option>
        </select>
      </div>
      <div class="flex flex-col gap-1">
        <Label for="order-qty">{{ $t('copyDesk.mirror.quantity') }}</Label>
        <Input
          id="order-qty"
          v-model="form.quantity"
          inputmode="decimal"
          autocomplete="off"
          class="font-mono tabular-nums"
        />
      </div>
      <div v-if="form.type === 'LIMIT'" class="flex flex-col gap-1">
        <Label for="order-price">{{ $t('copyDesk.lead.price') }}</Label>
        <Input
          id="order-price"
          v-model="form.price"
          inputmode="decimal"
          autocomplete="off"
          class="font-mono tabular-nums"
        />
      </div>
      <label class="col-span-2 flex items-center gap-2 text-sm sm:col-span-4">
        <Checkbox v-model="form.reduceOnly" :disabled="suspended" />
        {{ $t('copyDesk.lead.reduceOnly') }}
      </label>
      <Button type="submit" :disabled="state.busy.value">{{ $t('copyDesk.lead.place') }}</Button>
    </form>
    <SharedFormError :message="message" />

    <div class="flex flex-col gap-2">
      <div class="flex items-center justify-between">
        <h3 class="font-semibold">{{ $t('copyDesk.lead.openOrders') }}</h3>
        <Button
          v-if="state.orders.value.length"
          size="sm"
          variant="outline"
          :disabled="state.busy.value"
          @click="state.cancelAll()"
          >{{ $t('copyDesk.lead.cancelAll') }}</Button
        >
      </div>
      <p v-if="!state.orders.value.length" class="text-sm text-muted-foreground">
        {{ $t('copyDesk.lead.noOrders') }}
      </p>
      <div v-else class="overflow-x-auto">
        <table class="w-full text-left text-sm">
          <thead class="text-xs text-muted-foreground">
            <tr>
              <th class="py-1 pr-3">{{ $t('copyDesk.mirror.symbol') }}</th>
              <th class="py-1 pr-3">{{ $t('copyDesk.lead.sideType') }}</th>
              <th class="py-1 pr-3">{{ $t('copyDesk.lead.filled') }}</th>
              <th class="py-1 pr-3">{{ $t('copyDesk.lead.price') }}</th>
              <th class="py-1">
                <span class="sr-only">{{ $t('copyDesk.lead.actions') }}</span>
              </th>
            </tr>
          </thead>
          <tbody>
            <tr v-for="o in state.orders.value" :key="o.orderId" class="border-t">
              <td class="py-1 pr-3 font-mono">{{ o.symbol }}</td>
              <td class="py-1 pr-3">
                {{ $t(`copyDesk.side.${o.side.toLowerCase()}`) }} · {{ $t(`copyDesk.orderType.${o.type}`) }}
              </td>
              <td class="py-1 pr-3 font-mono tabular-nums">{{ o.executedQuantity }} / {{ o.quantity }}</td>
              <td class="py-1 pr-3 font-mono tabular-nums">{{ o.price ?? '-' }}</td>
              <td class="py-1 text-right">
                <Button
                  size="sm"
                  variant="ghost"
                  :disabled="state.busy.value"
                  @click="state.cancelOrder(o.orderId)"
                  >{{ $t('copyDesk.lead.cancel') }}</Button
                >
              </td>
            </tr>
          </tbody>
        </table>
      </div>
    </div>

    <div class="flex flex-col gap-2">
      <h3 class="font-semibold">{{ $t('copyDesk.lead.positions') }}</h3>
      <p v-if="!state.positions.value.length" class="text-sm text-muted-foreground">
        {{ $t('copyDesk.lead.noPositions') }}
      </p>
      <div v-else class="overflow-x-auto">
        <table class="w-full text-left text-sm">
          <thead class="text-xs text-muted-foreground">
            <tr>
              <th class="py-1 pr-3">{{ $t('copyDesk.mirror.symbol') }}</th>
              <th class="py-1 pr-3">{{ $t('copyDesk.lead.direction') }}</th>
              <th class="py-1 pr-3">{{ $t('copyDesk.mirror.quantity') }}</th>
              <th class="py-1 pr-3">{{ $t('copyDesk.lead.entry') }}</th>
              <th class="py-1 pr-3">{{ $t('copyDesk.lead.unrealized') }}</th>
              <th class="py-1">
                <span class="sr-only">{{ $t('copyDesk.lead.actions') }}</span>
              </th>
            </tr>
          </thead>
          <tbody>
            <tr v-for="p in state.positions.value" :key="p.symbol" class="border-t">
              <td class="py-1 pr-3 font-mono">{{ p.symbol }}</td>
              <td class="py-1 pr-3">
                {{ $t(`copyDesk.positionDirection.${p.direction}`) }} {{ p.leverage }}x
              </td>
              <td class="py-1 pr-3 font-mono tabular-nums">{{ p.quantity }}</td>
              <td class="py-1 pr-3 font-mono tabular-nums">{{ p.entryPrice ?? '-' }}</td>
              <td
                class="py-1 pr-3 font-mono tabular-nums"
                :class="{
                  'text-success': decimalTrend(p.unrealizedPnl) === 'up',
                  'text-destructive': decimalTrend(p.unrealizedPnl) === 'down',
                }"
              >
                {{ p.unrealizedPnl ?? '-' }}
              </td>
              <td class="py-1 text-right">
                <Button
                  size="sm"
                  variant="outline"
                  :disabled="state.busy.value"
                  @click="state.closePosition(p.symbol)"
                  >{{ $t('copyDesk.lead.close') }}</Button
                >
              </td>
            </tr>
          </tbody>
        </table>
      </div>
    </div>
  </Card>
</template>
