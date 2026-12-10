<script setup lang="ts">
import { computed, reactive, ref, watch } from 'vue';
import { useI18n } from '#imports';
import { toDisplay } from '@repo/core';
import { useErrorMessage } from '~/core/api/composables/use-error-message';
import { pushAlert } from '~/core/shell/alerts-store';
import SharedFormError from '~/shared/components/form-error.vue';
import { Button } from '~/shared/ui/button';
import { Card } from '~/shared/ui/card';
import { Input } from '~/shared/ui/input';
import { Label } from '~/shared/ui/label';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '~/shared/ui/select';
import { Slider } from '~/shared/ui/slider';
import { usePlacePerpOrder } from '../composables/use-place-perp-order';
import { rejectReasonKey } from '../futures-rules';
import {
  hasLimitPrice,
  isStop,
  marginNeeded,
  positionSideOf,
  reducesOnly,
  sizeForPercent,
} from '../order-validation';
import type {
  PerpDraft,
  PerpIntent,
  PerpKind,
  PerpMarket,
  PerpSide,
  PerpTif,
  PerpWorking,
  SettleFunds,
} from '../futures-trade-types';

/**
 * XUI-5 / XUI-15 / XUI-16: the futures order form (spot's column plus leverage). Long (buy) and
 * short (sell), limit (GTC, IOC, FOK, post-only), market, stop-market and stop-limit orders (a
 * stop price on the mark or the last price, FUT-18), an attached take-profit and stop-loss (FUT-8),
 * reduce-only (FUT-4) or, in hedge mode, open / close of a position side (RSK-53, XUI-22), a
 * leverage slider up to the market's cap (RSK-10), the margin the order
 * takes and the available futures balance. Every number is a decimal string checked on scaled
 * integers (XUI-7).
 */
const props = defineProps<{
  market: PerpMarket;
  funds: SettleFunds | null;
  /** Leverage of the member's open position on this symbol, `null` when flat. */
  positionLeverage: number | null;
  signedIn: boolean;
  /** The member's position mode is hedge (RSK-53). */
  hedge?: boolean;
}>();
const emit = defineEmits<{ placed: [] }>();
const side = defineModel<PerpSide>('side', { default: 'BUY' });

const { t } = useI18n();
const futuresError = useErrorMessage('futuresTrade');
const place = usePlacePerpOrder();

const startLeverage = () => Math.min(props.positionLeverage ?? 10, props.market.maxLeverage);
const draft = reactive<PerpDraft>({
  side: side.value,
  kind: 'LIMIT',
  tif: 'GTC',
  price: props.market.markPrice ?? props.market.lastPrice ?? '',
  quantity: '',
  reduceOnly: false,
  intent: 'OPEN',
  leverage: startLeverage(),
  stopPrice: '',
  workingType: 'MARK',
  takeProfit: '',
  stopLoss: '',
});
const percent = ref([0]);
const leverageModel = computed(() => [draft.leverage]);
const halted = computed(() => props.market.status === 'HALTED');
const isLimit = computed(() => hasLimitPrice(draft));
const isStopKind = computed(() => isStop(draft));
const available = computed(() =>
  props.funds ? `${toDisplay(props.funds.availableMinor, props.funds.scale)} ${props.funds.code}` : '—',
);
const needMinor = computed(() => marginNeeded(draft, props.market, props.funds));
const closing = computed(() => reducesOnly(draft, props.hedge ?? false));
const sideLabel = computed(() => positionSideOf(draft, true));
const needText = computed(() =>
  needMinor.value !== null && props.funds
    ? `${toDisplay(needMinor.value, props.funds.scale)} ${props.funds.code}`
    : '—',
);
const message = computed(() => futuresError(place.failure.value));
const issueText = computed(() =>
  place.issue.value
    ? t(`futuresTrade.form.issues.${place.issue.value}`, {
        tick: props.market.tickSize,
        step: props.market.stepSize,
        min: props.market.minNotional,
        max: props.market.maxLeverage,
      })
    : null,
);

watch(side, (value) => {
  draft.side = value;
  percent.value = [0];
  place.reset();
});
watch(
  () => props.market.symbol,
  () => {
    draft.price = props.market.markPrice ?? props.market.lastPrice ?? '';
    draft.quantity = '';
    draft.stopPrice = '';
    draft.takeProfit = '';
    draft.stopLoss = '';
    draft.leverage = startLeverage();
    percent.value = [0];
    place.reset();
  },
);
// The position's leverage shows once it is known; the price fills once the market has one.
watch(
  () => props.positionLeverage,
  (value) => {
    if (value) draft.leverage = Math.min(value, props.market.maxLeverage);
  },
);
watch(
  () => props.market.markPrice,
  (price) => {
    if (price && draft.price === '') draft.price = price;
  },
);

function onKind(value: unknown) {
  draft.kind = value as PerpKind;
  percent.value = [0];
  place.reset();
}
function onIntent(next: PerpIntent) {
  draft.intent = next;
  percent.value = [0];
  place.reset();
}
function onLeverage(value: number[] | undefined) {
  draft.leverage = value?.[0] ?? 1;
  place.reset();
}
function onSlider(value: number[] | undefined) {
  percent.value = value ?? [0];
  const size = sizeForPercent(draft, props.market, props.funds, percent.value[0] ?? 0);
  if (size) draft.quantity = size;
}

async function submit() {
  const order = await place.submit(
    props.market.symbol,
    { ...draft },
    props.market,
    props.funds,
    props.positionLeverage,
    props.hedge ?? false,
  );
  if (!order) return;
  place.reset();
  draft.quantity = '';
  draft.takeProfit = '';
  draft.stopLoss = '';
  percent.value = [0];
  // SPT-12: the engine answers 200 with `REJECTED` and a reason; that is not a sent order (XUI-23).
  if (order.status === 'REJECTED') {
    const reason = t(`futuresTrade.form.rejectReasons.${rejectReasonKey(order.rejectReason)}`);
    pushAlert(t('futuresTrade.form.rejected', { reason }), { status: 'error' });
  } else {
    pushAlert(t('futuresTrade.form.placed'), { status: 'success' });
  }
  emit('placed');
}
</script>

<template>
  <Card
    id="futures-order-form"
    class="flex w-full flex-col gap-3 p-3"
    :aria-label="$t('futuresTrade.form.title')"
  >
    <div class="grid grid-cols-2 gap-1 rounded-md bg-muted p-1" role="tablist">
      <button
        v-for="s in ['BUY', 'SELL'] as const"
        :key="s"
        type="button"
        role="tab"
        :aria-selected="side === s"
        class="h-8 rounded-md text-sm font-semibold"
        :class="
          side === s
            ? s === 'BUY'
              ? 'bg-success text-success-foreground'
              : 'bg-destructive text-destructive-foreground'
            : 'text-muted-foreground'
        "
        @click="side = s"
      >
        {{ $t(`futuresTrade.form.side.${s}`) }}
      </button>
    </div>

    <form class="flex flex-col gap-3" novalidate @submit.prevent="submit">
      <div class="grid grid-cols-2 gap-2">
        <div class="flex flex-col gap-1">
          <Label for="perp-kind">{{ $t('futuresTrade.form.type') }}</Label>
          <Select :model-value="draft.kind" @update:model-value="onKind">
            <SelectTrigger id="perp-kind" class="h-8"><SelectValue /></SelectTrigger>
            <SelectContent>
              <SelectItem value="LIMIT">{{ $t('futuresTrade.form.kind.LIMIT') }}</SelectItem>
              <SelectItem value="MARKET">{{ $t('futuresTrade.form.kind.MARKET') }}</SelectItem>
              <SelectItem value="STOP_MARKET">{{ $t('futuresTrade.form.kind.STOP_MARKET') }}</SelectItem>
              <SelectItem value="STOP_LIMIT">{{ $t('futuresTrade.form.kind.STOP_LIMIT') }}</SelectItem>
            </SelectContent>
          </Select>
        </div>
        <div v-if="isLimit" class="flex flex-col gap-1">
          <Label for="perp-tif">{{ $t('futuresTrade.form.tif') }}</Label>
          <Select :model-value="draft.tif" @update:model-value="draft.tif = $event as PerpTif">
            <SelectTrigger id="perp-tif" class="h-8"><SelectValue /></SelectTrigger>
            <SelectContent>
              <SelectItem v-for="tif in ['GTC', 'IOC', 'FOK', 'POST_ONLY']" :key="tif" :value="tif">
                {{ $t(`futuresTrade.form.tifs.${tif}`) }}
              </SelectItem>
            </SelectContent>
          </Select>
        </div>
      </div>

      <div class="flex flex-col gap-1">
        <div class="flex items-center justify-between text-xs">
          <Label>{{ $t('futuresTrade.form.leverage') }}</Label>
          <span class="font-mono font-semibold tabular-nums">{{ draft.leverage }}×</span>
        </div>
        <Slider
          :model-value="leverageModel"
          :min="1"
          :max="market.maxLeverage"
          :step="1"
          :disabled="!signedIn"
          :thumb-labels="[$t('futuresTrade.form.leverage')]"
          @update:model-value="onLeverage"
        />
        <div class="flex justify-between text-xs text-muted-foreground" aria-hidden="true">
          <span>1×</span>
          <span>{{ market.maxLeverage }}×</span>
        </div>
      </div>

      <div class="flex justify-between text-xs text-muted-foreground">
        <span>{{ $t('futuresTrade.form.available') }}</span>
        <span class="font-mono tabular-nums">{{ available }}</span>
      </div>

      <div v-if="isStopKind" class="grid grid-cols-2 gap-2">
        <div class="flex flex-col gap-1">
          <Label for="perp-stop">{{ $t('futuresTrade.form.stopPrice', { asset: funds?.code ?? '' }) }}</Label>
          <Input
            id="perp-stop"
            v-model="draft.stopPrice"
            inputmode="decimal"
            autocomplete="off"
            class="h-9 font-mono tabular-nums"
            :placeholder="market.tickSize"
          />
        </div>
        <div class="flex flex-col gap-1">
          <Label for="perp-working">{{ $t('futuresTrade.form.working') }}</Label>
          <Select
            :model-value="draft.workingType"
            @update:model-value="draft.workingType = $event as PerpWorking"
          >
            <SelectTrigger id="perp-working" class="h-9"><SelectValue /></SelectTrigger>
            <SelectContent>
              <SelectItem v-for="w in ['MARK', 'LAST']" :key="w" :value="w">
                {{ $t(`futuresTrade.form.workings.${w}`) }}
              </SelectItem>
            </SelectContent>
          </Select>
        </div>
      </div>

      <div v-if="isLimit" class="flex flex-col gap-1">
        <Label for="perp-price">{{ $t('futuresTrade.form.price', { asset: funds?.code ?? '' }) }}</Label>
        <Input
          id="perp-price"
          v-model="draft.price"
          inputmode="decimal"
          autocomplete="off"
          class="h-9 font-mono tabular-nums"
          :placeholder="market.tickSize"
        />
      </div>

      <div class="flex flex-col gap-1">
        <Label for="perp-qty">{{ $t('futuresTrade.form.quantity', { asset: market.baseCode }) }}</Label>
        <Input
          id="perp-qty"
          v-model="draft.quantity"
          inputmode="decimal"
          autocomplete="off"
          class="h-9 font-mono tabular-nums"
          :placeholder="market.stepSize"
        />
      </div>

      <div class="flex flex-col gap-1">
        <Slider
          :model-value="percent"
          :min="0"
          :max="100"
          :step="25"
          :disabled="!signedIn || !funds"
          :thumb-labels="[$t('futuresTrade.form.percent')]"
          @update:model-value="onSlider"
        />
        <div class="flex justify-between text-xs text-muted-foreground" aria-hidden="true">
          <span v-for="p in [0, 25, 50, 75, 100]" :key="p">{{ p }}%</span>
        </div>
      </div>

      <div v-if="hedge" class="flex flex-col gap-1">
        <div
          class="grid grid-cols-2 gap-1 rounded-md bg-muted p-1"
          role="radiogroup"
          :aria-label="$t('futuresTrade.form.intent')"
        >
          <button
            v-for="i in ['OPEN', 'CLOSE'] as const"
            :key="i"
            type="button"
            role="radio"
            :aria-checked="draft.intent === i"
            class="h-7 rounded-md text-xs font-semibold"
            :class="draft.intent === i ? 'bg-background' : 'text-muted-foreground'"
            @click="onIntent(i)"
          >
            {{ $t(`futuresTrade.form.intents.${i}`) }}
          </button>
        </div>
        <p class="text-xs text-muted-foreground">
          {{ $t(`futuresTrade.form.hedgeSide.${sideLabel}`) }}
        </p>
      </div>
      <label v-else class="flex items-center gap-2 text-sm">
        <input v-model="draft.reduceOnly" type="checkbox" class="size-4 accent-primary" />
        {{ $t('futuresTrade.form.reduceOnly') }}
      </label>

      <fieldset class="grid grid-cols-2 gap-2">
        <div class="flex flex-col gap-1">
          <Label for="perp-tp">{{ $t('futuresTrade.form.takeProfit') }}</Label>
          <Input
            id="perp-tp"
            v-model="draft.takeProfit"
            inputmode="decimal"
            autocomplete="off"
            class="h-8 font-mono tabular-nums"
            :placeholder="market.tickSize"
          />
        </div>
        <div class="flex flex-col gap-1">
          <Label for="perp-sl">{{ $t('futuresTrade.form.stopLoss') }}</Label>
          <Input
            id="perp-sl"
            v-model="draft.stopLoss"
            inputmode="decimal"
            autocomplete="off"
            class="h-8 font-mono tabular-nums"
            :placeholder="market.tickSize"
          />
        </div>
      </fieldset>
      <p class="text-xs text-muted-foreground">{{ $t('futuresTrade.form.tpslHint') }}</p>

      <dl class="flex flex-col gap-1 text-xs text-muted-foreground">
        <div class="flex justify-between">
          <dt>{{ $t('futuresTrade.form.marginNeeded') }}</dt>
          <dd class="font-mono tabular-nums">{{ closing ? '0' : needText }}</dd>
        </div>
        <div class="flex justify-between">
          <dt>{{ $t('futuresTrade.form.minNotional') }}</dt>
          <dd class="font-mono tabular-nums">{{ market.minNotional }} {{ funds?.code }}</dd>
        </div>
        <div class="flex justify-between">
          <dt>{{ $t('futuresTrade.form.fees') }}</dt>
          <dd class="font-mono tabular-nums">
            {{
              $t('futuresTrade.form.feesValue', {
                maker: market.makerFeeBps / 100,
                taker: market.takerFeeBps / 100,
              })
            }}
          </dd>
        </div>
      </dl>

      <SharedFormError :message="issueText ?? message" />
      <p v-if="halted" class="text-xs text-warning" role="status">{{ $t('futuresTrade.form.halted') }}</p>

      <Button
        v-if="signedIn"
        type="submit"
        class="h-10"
        :class="
          side === 'BUY'
            ? 'bg-success text-success-foreground hover:bg-success/90'
            : 'bg-destructive text-destructive-foreground hover:bg-destructive/90'
        "
        :disabled="place.submitting.value || halted"
      >
        {{
          place.submitting.value
            ? $t('futuresTrade.form.sending')
            : hedge
              ? $t(`futuresTrade.form.hedgeSubmit.${draft.intent}.${sideLabel}`, { asset: market.baseCode })
              : $t(`futuresTrade.form.submit.${side}`, { asset: market.baseCode })
        }}
      </Button>
      <p v-else class="text-sm text-muted-foreground">{{ $t('futuresTrade.form.signIn') }}</p>
    </form>
  </Card>
</template>
