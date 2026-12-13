<script setup lang="ts">
import { Skeleton } from '~/shared/ui/skeleton';
import { computed, ref } from 'vue';
import { useHead, useI18n } from '#imports';
import LoadError from '~/shared/components/load-error.vue';
import EmptyState from '~/shared/components/empty-state.vue';
import { Button } from '~/shared/ui/button';
import { useErrorMessage } from '~/core/api/composables/use-error-message';
import { CandleChart } from '~/features/chart';
import {
  BinaryAccountBar,
  BinaryOrderForm,
  BinaryOrderList,
  BinaryRoundHistory,
  BinaryRoundPanel,
  ROUND_LENGTHS,
  baseOfIndex,
  binarySymbolCode,
  useBinaryAccount,
  useBinaryOrders,
  useBinaryRounds,
  useNow,
} from '~/features/binary';
import type { RoundLength } from '~/features/binary';

/** XUI-3: the binary screen of one index (`BTCUSDT`): rounds of 1m and 5m, Up / Down, results. */
const props = defineProps<{ symbol: string }>();
const { t } = useI18n();
const binaryError = useErrorMessage('binary');

const length = ref<RoundLength>(1);
const base = computed(() => baseOfIndex(props.symbol));
const code = computed(() => binarySymbolCode(props.symbol, length.value));

const now = useNow();
const account = useBinaryAccount();
const rounds = useBinaryRounds(() => code.value);
const orders = useBinaryOrders(
  () => account.book.value,
  () => void account.refresh(),
  () => rounds.rounds.value,
);

const strike = computed(() => {
  const price = rounds.liveRound.value?.openPrice;
  return price ? Number(price) : null;
});

// XUI-3: candles short enough to watch a round move: 15s for 1m rounds, 1m for 5m rounds.
const chartInterval = computed(() => (length.value === 1 ? '15s' : '1m'));

const chartMarkers = computed(() => {
  const round = rounds.liveRound.value;
  if (!round) return [];
  return [
    { time: Date.parse(round.locksAt) / 1000, label: t('binary.chart.lock') },
    { time: Date.parse(round.settlesAt) / 1000, label: t('binary.chart.settle') },
  ];
});

async function onPlaced(order: Parameters<typeof orders.upsert>[0]) {
  orders.upsert(order);
  await account.refresh();
}

useHead({ title: () => t('app.trade.binary.detail.title', { symbol: base.value ?? props.symbol }) });
</script>

<template>
  <section class="flex flex-col gap-4">
    <EmptyState
      v-if="!base"
      :title="$t('binary.unknown.title')"
      :description="$t('binary.unknown.description', { symbol })"
    />
    <template v-else>
      <header class="flex flex-wrap items-center justify-between gap-3">
        <h1 class="text-2xl font-extrabold">{{ $t('binary.title', { symbol: `${base}/USDT` }) }}</h1>
        <div class="flex gap-1" role="group" :aria-label="$t('binary.length.label')">
          <Button
            v-for="item in ROUND_LENGTHS"
            :key="item"
            type="button"
            size="sm"
            :variant="item === length ? 'default' : 'outline'"
            :aria-pressed="item === length"
            :data-testid="`length-${item}`"
            @click="length = item"
          >
            {{ $t('binary.length.minutes', { n: item }) }}
          </Button>
        </div>
      </header>

      <BinaryAccountBar :account="account" />

      <CandleChart
        :symbol="symbol"
        kind="index"
        :intervals="[]"
        :interval="chartInterval"
        recent
        :markers="chartMarkers"
        :strike="strike"
        :strike-title="$t('binary.round.strike')"
      />

      <LoadError
        v-if="rounds.failure.value && !rounds.rounds.value.length"
        :message="binaryError(rounds.failure.value)"
        @retry="rounds.refresh"
      />
      <div v-if="rounds.loading.value && !rounds.rounds.value.length" class="grid gap-3 sm:grid-cols-2">
        <Skeleton v-for="n in 2" :key="n" class="h-36 rounded-xl" />
      </div>
      <BinaryRoundPanel v-else :open="rounds.openRound.value" :live="rounds.liveRound.value" :now="now" />

      <div class="grid gap-4 lg:grid-cols-[minmax(0,1fr)_20rem]">
        <div class="flex flex-col gap-4">
          <BinaryOrderList
            :orders="orders.orders.value"
            :loading="orders.loading.value"
            :failure="orders.failure.value ? binaryError(orders.failure.value) : ''"
            @retry="orders.refresh"
          />
          <Skeleton v-if="rounds.loading.value && !rounds.rounds.value.length" class="h-40 rounded-xl" />
          <BinaryRoundHistory v-else :rounds="rounds.history.value" />
        </div>
        <BinaryOrderForm
          class="order-first lg:order-none"
          :round="rounds.openRound.value"
          :book="account.book.value"
          :available-minor="account.binaryMinor.value"
          :now="now"
          @placed="onPlaced"
        />
      </div>
    </template>
  </section>
</template>
