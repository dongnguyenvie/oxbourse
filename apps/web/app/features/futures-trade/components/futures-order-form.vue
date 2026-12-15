<script setup lang="ts">
import { computed, reactive, ref, watch } from 'vue';
import { useI18n } from '#imports';
import { formatAssetAmount } from '~/shared/utils/format-amount';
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
import { useOrderPreview } from '../composables/use-order-preview';
import { hasLimitPrice, isStop, positionSideOf, reducesOnly } from '../order-validation';
import { previewBody, refusalKey, type SizeIntent } from '../preview-request';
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
 * leverage slider up to the market's cap (RSK-10), the holds the order takes and the available futures
 * balance, both from the quote of `previewFuturesOrder` (FUT-27, XUI-34): the form keeps syntax
 * checks only and sends nothing without a quote of exactly its draft. Every number is a decimal string checked on scaled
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
/** XUI-34: the size is a typed quantity or a share of the margin, never both. */
const size = ref<SizeIntent>({ mode: 'quantity' });
const leverageModel = computed(() => [draft.leverage]);
const halted = computed(() => props.market.status === 'HALTED');
const isLimit = computed(() => hasLimitPrice(draft));
const isStopKind = computed(() => isStop(draft));
const available = computed(() =>
  props.funds
    ? `${formatAssetAmount(props.funds.availableMinor, props.funds.scale, props.funds.code)} ${props.funds.code}`
    : '—',
);
const closing = computed(() => reducesOnly(draft, props.hedge ?? false));
const sideLabel = computed(() => positionSideOf(draft, true));

const body = computed(() => previewBody(props.market.symbol, draft, props.hedge === true, size.value));
// what a quote also depends on: the symbol, the mode, the balance and the open position
const context = computed(
  () =>
    `${props.market.symbol}|${props.hedge === true}|${props.funds?.availableMinor ?? ''}|${props.positionLeverage ?? ''}`,
);
const preview = useOrderPreview(
  body,
  context,
  computed(() => props.signedIn),
);
const quote = computed(() => preview.quote.value);
const refusal = computed(() =>
  quote.value && !quote.value.eligible
    ? t(`futuresTrade.form.refusals.${refusalKey(quote.value.refusalCode)}`)
    : null,
);
const code = computed(() => props.funds?.code ?? '');
/** In percent mode the field shows the whole-lot size the quote selected. */
const shownQuantity = computed(() => {
  if (size.value.mode === 'quantity') return draft.quantity;
  const q = quote.value?.admittedQuantity;
  return q && /[1-9]/.test(q) ? q : '';
});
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
    size.value = { mode: 'quantity' };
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
  place.reset();
}
function onIntent(next: PerpIntent) {
  draft.intent = next;
  place.reset();
}
function onLeverage(value: number[] | undefined) {
  draft.leverage = value?.[0] ?? 1;
  place.reset();
}
/** A share of the margin is the size the quote selects (FUT-28); 0 is a typed quantity again. */
function onSlider(value: number[] | undefined) {
  percent.value = value ?? [0];
  const share = percent.value[0] ?? 0;
  if (share === 0) {
    size.value = { mode: 'quantity' };
    draft.quantity = '';
  } else {
    size.value = { mode: 'percent', percent: share };
  }
}
/** Typing a quantity ends the share: the two intents never mix (XUI-34). */
function onQuantity(value: string | number) {
  size.value = { mode: 'quantity' };
  percent.value = [0];
  draft.quantity = String(value);
}

async function submit() {
  // no quote of exactly this draft, no order: the old local check is gone (XUI-34)
  if (!preview.canSubmit.value || !quote.value) return;
  const sized = size.value.mode === 'percent' ? quote.value.admittedQuantity : draft.quantity;
  const order = await place.submit(
    props.market.symbol,
    { ...draft, quantity: sized },
    props.market,
    props.positionLeverage,
    props.hedge ?? false,
  );
  if (!order) {
    // FUT-28: a leverage change that went through stays; the account shows where it stands
    if (place.leverageChanged.value !== null) emit('placed');
    return;
  }
  place.reset();
  draft.quantity = '';
  draft.takeProfit = '';
  draft.stopLoss = '';
  percent.value = [0];
  size.value = { mode: 'quantity' };
  // SPT-12: the engine answers 200 with `REJECTED` and a reason; that is not a sent order (XUI-23).
  if (order.status === 'REJECTED') {
    const reason = t(`futuresTrade.form.rejectReasons.${rejectReasonKey(order.rejectReason)}`);
    pushAlert(t('futuresTrade.form.rejected', { reason }), { status: 'error' });
  } else if (order.status === 'PENDING') {
    pushAlert(t('futuresTrade.form.pending'), { status: 'info' });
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
      <div class="grid grid-cols-[repeat(auto-fit,minmax(12rem,1fr))] gap-2">
        <div class="flex flex-col gap-1">
          <Label for="perp-kind">{{ $t('futuresTrade.form.type') }}</Label>
          <Select :model-value="draft.kind" @update:model-value="onKind">
            <SelectTrigger id="perp-kind" size="sm" class="w-full"><SelectValue /></SelectTrigger>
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
            <SelectTrigger id="perp-tif" size="sm" class="w-full"><SelectValue /></SelectTrigger>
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
        <span class="num">{{ available }}</span>
      </div>

      <div v-if="isStopKind" class="grid grid-cols-2 gap-2">
        <div class="flex flex-col gap-1">
          <Label for="perp-stop">{{ $t('futuresTrade.form.stopPrice', { asset: funds?.code ?? '' }) }}</Label>
          <Input
            id="perp-stop"
            v-model="draft.stopPrice"
            inputmode="decimal"
            autocomplete="off"
            class="h-9 num"
            :placeholder="market.tickSize"
          />
        </div>
        <div class="flex flex-col gap-1">
          <Label for="perp-working">{{ $t('futuresTrade.form.working') }}</Label>
          <Select
            :model-value="draft.workingType"
            @update:model-value="draft.workingType = $event as PerpWorking"
          >
            <SelectTrigger id="perp-working" size="sm" class="w-full"><SelectValue /></SelectTrigger>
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
          class="h-9 num"
          :placeholder="market.tickSize"
        />
      </div>

      <div class="flex flex-col gap-1">
        <Label for="perp-qty">{{ $t('futuresTrade.form.quantity', { asset: market.baseCode }) }}</Label>
        <Input
          id="perp-qty"
          :model-value="shownQuantity"
          inputmode="decimal"
          autocomplete="off"
          class="h-9 num"
          :placeholder="market.stepSize"
          @update:model-value="onQuantity"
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
            class="h-8 num"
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
            class="h-8 num"
            :placeholder="market.tickSize"
          />
        </div>
      </fieldset>
      <p class="text-xs text-muted-foreground">{{ $t('futuresTrade.form.tpslHint') }}</p>

      <dl class="flex flex-col gap-1 text-xs text-muted-foreground">
        <template v-if="quote">
          <div class="flex justify-between" :class="{ 'opacity-60': preview.stale.value }">
            <dt>{{ $t('futuresTrade.form.quote.initialMargin') }}</dt>
            <dd class="num">{{ quote.initialMargin }} {{ code }}</dd>
          </div>
          <div class="flex justify-between" :class="{ 'opacity-60': preview.stale.value }">
            <dt>{{ $t('futuresTrade.form.quote.feeReserve') }}</dt>
            <dd class="num">{{ quote.feeReserve }} {{ code }}</dd>
          </div>
          <div
            v-if="quote.attachedReserve !== '0' && Number(quote.attachedReserve) !== 0"
            class="flex justify-between"
            :class="{ 'opacity-60': preview.stale.value }"
          >
            <dt>{{ $t('futuresTrade.form.quote.attachedReserve') }}</dt>
            <dd class="num">{{ quote.attachedReserve }} {{ code }}</dd>
          </div>
          <div
            v-if="Number(quote.leverageTopUp) !== 0"
            class="flex justify-between"
            :class="{ 'opacity-60': preview.stale.value }"
          >
            <dt>{{ $t('futuresTrade.form.quote.leverageTopUp') }}</dt>
            <dd class="num">{{ quote.leverageTopUp }} {{ code }}</dd>
          </div>
          <div
            class="flex justify-between font-semibold text-foreground"
            :class="{ 'opacity-60': preview.stale.value }"
          >
            <dt>{{ $t('futuresTrade.form.quote.total') }}</dt>
            <dd class="num">{{ quote.totalRequired }} {{ code }}</dd>
          </div>
          <div class="flex justify-between" :class="{ 'opacity-60': preview.stale.value }">
            <dt>{{ $t('futuresTrade.form.quote.availableAfter') }}</dt>
            <dd class="num">{{ quote.availableAfter }} {{ code }}</dd>
          </div>
        </template>
        <p v-if="!signedIn || preview.status.value === 'idle'" class="text-xs">
          {{ closing ? $t('futuresTrade.form.quote.closeHint') : $t('futuresTrade.form.quote.idle') }}
        </p>
        <p v-else-if="preview.status.value === 'loading'" class="text-xs" role="status">
          {{ $t('futuresTrade.form.quote.loading') }}
        </p>
        <p v-else-if="preview.status.value === 'failed'" class="text-xs text-destructive" role="alert">
          {{ $t('futuresTrade.form.quote.failed') }}
          <button type="button" class="underline" @click="preview.refresh()">
            {{ $t('futuresTrade.form.quote.retry') }}
          </button>
        </p>
        <p v-else-if="refusal" class="text-xs text-destructive" role="alert">{{ refusal }}</p>
        <p v-else-if="quote" class="text-xs">{{ $t('futuresTrade.form.quote.estimate') }}</p>
        <p v-if="preview.stale.value && preview.status.value !== 'failed'" class="text-xs" role="status">
          {{ $t('futuresTrade.form.quote.stale') }}
        </p>
        <p v-if="closing" class="text-xs">{{ $t('futuresTrade.form.quote.closeFee') }}</p>
        <div class="flex justify-between">
          <dt>{{ $t('futuresTrade.form.minNotional') }}</dt>
          <dd class="num">{{ market.minNotional }} {{ funds?.code }}</dd>
        </div>
        <div class="flex justify-between">
          <dt>{{ $t('futuresTrade.form.fees') }}</dt>
          <dd class="num">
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
      <p v-if="place.leverageChanged.value !== null" class="text-xs text-warning" role="status">
        {{ $t('futuresTrade.form.leverageKept', { leverage: place.leverageChanged.value }) }}
      </p>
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
        :disabled="place.submitting.value || halted || !preview.canSubmit.value"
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
