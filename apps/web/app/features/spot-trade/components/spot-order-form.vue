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
import { notionalOf } from '../decimal';
import { usePlaceSpotOrder } from '../composables/use-place-spot-order';
import { sizeForPercent } from '../order-validation';
import type {
  AssetFunds,
  OrderDraft,
  OrderKind,
  OrderSide,
  OrderTif,
  TradeMarket,
} from '../spot-trade-types';

/**
 * XUI-4 / XUI-7: the spot order form (mockup: the 304px column, a sticky buy/sell bar under
 * 760px). Limit (GTC, IOC, FOK, post-only) and market orders (SPT-2; stop orders are spot v2);
 * every number is a decimal string checked against the market's tick, lot and minimum notional
 * (SPT-10) and the available balance, a "% of balance" slider fills the size. The side is a model
 * so the page's mobile bar can switch it.
 */
const props = defineProps<{
  market: TradeMarket;
  base: AssetFunds | null;
  quote: AssetFunds | null;
  signedIn: boolean;
}>();
const emit = defineEmits<{ placed: [] }>();
const side = defineModel<OrderSide>('side', { default: 'BUY' });

const { t } = useI18n();
const spotError = useErrorMessage('spotTrade');
const place = usePlaceSpotOrder();

const draft = reactive<OrderDraft>({
  side: side.value,
  kind: 'LIMIT',
  tif: 'GTC',
  price: props.market.lastPrice ?? '',
  quantity: '',
  quoteQuantity: '',
});
const percent = ref([0]);
const halted = computed(() => props.market.status === 'HALTED');
const isLimit = computed(() => draft.kind === 'LIMIT');
const byQuote = computed(() => draft.kind === 'MARKET' && draft.side === 'BUY');
const spendAsset = computed(() => (draft.side === 'BUY' ? props.quote : props.base));
const available = computed(() => {
  const a = spendAsset.value;
  return a ? `${formatAssetAmount(a.availableMinor, a.scale, a.code)} ${a.code}` : '—';
});
const total = computed(() => (isLimit.value ? notionalOf(draft.price, draft.quantity) : null));
const message = computed(() => spotError(place.failure.value));
const issueText = computed(() =>
  place.issue.value
    ? t(`spotTrade.form.issues.${place.issue.value}`, {
        tick: props.market.tickSize,
        step: props.market.stepSize,
        min: props.market.minNotional,
      })
    : null,
);

// SPT-12 reject reasons; an unknown or missing reason shows the generic text.
const REJECT_REASONS = [
  'duplicate_order',
  'zero_size',
  'zero_price',
  'overflow',
  'post_only_would_take',
  'fok_unfillable',
  'no_liquidity',
  'deadline_passed',
  'unknown_symbol',
  'malformed',
  'engine_unavailable',
] as const;
function rejectText(reason: string | null | undefined): string {
  const known = REJECT_REASONS.find((r) => r === reason);
  return t(`spotTrade.form.rejectReasons.${known ?? 'unknown'}`);
}

watch(side, (value) => {
  draft.side = value;
  percent.value = [0];
  place.reset();
});
watch(
  () => props.market.symbol,
  () => {
    draft.price = props.market.lastPrice ?? '';
    draft.quantity = '';
    draft.quoteQuantity = '';
    percent.value = [0];
    place.reset();
  },
);
// The last price fills the price field once, when the market first has one.
watch(
  () => props.market.lastPrice,
  (price) => {
    if (price && draft.price === '') draft.price = price;
  },
);

function setSide(next: OrderSide) {
  side.value = next;
}
function onKind(value: unknown) {
  draft.kind = value as OrderKind;
  percent.value = [0];
  place.reset();
}
function onSlider(value: number[] | undefined) {
  percent.value = value ?? [0];
  const size = sizeForPercent(draft, props.market, props.base, props.quote, percent.value[0] ?? 0);
  if (!size) return;
  if (size.quantity !== undefined) draft.quantity = size.quantity;
  if (size.quoteQuantity !== undefined) draft.quoteQuantity = size.quoteQuantity;
}

async function submit() {
  const order = await place.submit(props.market.symbol, { ...draft }, props.market, props.base, props.quote);
  if (!order) return;
  place.reset();
  draft.quantity = '';
  draft.quoteQuantity = '';
  percent.value = [0];
  // SPT-12: the engine answers 200 with `REJECTED` and a reason; that is not a sent order (XUI-10).
  if (order.status === 'REJECTED') {
    pushAlert(t('spotTrade.form.rejected', { reason: rejectText(order.rejectReason) }), { status: 'error' });
  } else {
    pushAlert(t('spotTrade.form.placed'), { status: 'success' });
  }
  emit('placed');
}
</script>

<template>
  <Card id="spot-order-form" class="flex w-full flex-col gap-3 p-3" :aria-label="$t('spotTrade.form.title')">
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
        @click="setSide(s)"
      >
        {{ $t(`spotTrade.form.side.${s}`) }}
      </button>
    </div>

    <form class="flex flex-col gap-3" novalidate @submit.prevent="submit">
      <!-- XUI-30: side by side only while each select still fits its longest label. -->
      <div class="grid grid-cols-[repeat(auto-fit,minmax(12rem,1fr))] gap-2">
        <div class="flex flex-col gap-1">
          <Label for="spot-kind">{{ $t('spotTrade.form.type') }}</Label>
          <Select :model-value="draft.kind" @update:model-value="onKind">
            <SelectTrigger id="spot-kind" size="sm" class="w-full">
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              <SelectItem value="LIMIT">{{ $t('spotTrade.form.kind.LIMIT') }}</SelectItem>
              <SelectItem value="MARKET">{{ $t('spotTrade.form.kind.MARKET') }}</SelectItem>
            </SelectContent>
          </Select>
        </div>
        <div v-if="isLimit" class="flex flex-col gap-1">
          <Label for="spot-tif">{{ $t('spotTrade.form.tif') }}</Label>
          <Select :model-value="draft.tif" @update:model-value="draft.tif = $event as OrderTif">
            <SelectTrigger id="spot-tif" size="sm" class="w-full">
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              <SelectItem v-for="tif in ['GTC', 'IOC', 'FOK', 'POST_ONLY']" :key="tif" :value="tif">
                {{ $t(`spotTrade.form.tifs.${tif}`) }}
              </SelectItem>
            </SelectContent>
          </Select>
        </div>
      </div>
      <p class="text-xs text-muted-foreground">{{ $t('spotTrade.form.stopSoon') }}</p>

      <div class="flex flex-col gap-1">
        <div class="flex justify-between text-xs text-muted-foreground">
          <span>{{ $t('spotTrade.form.available') }}</span>
          <span class="num">{{ available }}</span>
        </div>
      </div>

      <div v-if="isLimit" class="flex flex-col gap-1">
        <Label for="spot-price">{{ $t('spotTrade.form.price', { asset: quote?.code ?? '' }) }}</Label>
        <Input
          id="spot-price"
          v-model="draft.price"
          inputmode="decimal"
          autocomplete="off"
          class="h-9 num"
          :placeholder="market.tickSize"
        />
      </div>

      <div v-if="byQuote" class="flex flex-col gap-1">
        <Label for="spot-quote">{{ $t('spotTrade.form.spend', { asset: quote?.code ?? '' }) }}</Label>
        <Input
          id="spot-quote"
          v-model="draft.quoteQuantity"
          inputmode="decimal"
          autocomplete="off"
          class="h-9 num"
          :placeholder="market.minNotional"
        />
      </div>
      <div v-else class="flex flex-col gap-1">
        <Label for="spot-qty">{{ $t('spotTrade.form.quantity', { asset: base?.code ?? '' }) }}</Label>
        <Input
          id="spot-qty"
          v-model="draft.quantity"
          inputmode="decimal"
          autocomplete="off"
          class="h-9 num"
          :placeholder="market.stepSize"
        />
      </div>

      <div class="flex flex-col gap-1">
        <Slider
          :model-value="percent"
          :min="0"
          :max="100"
          :step="25"
          :disabled="!signedIn || !spendAsset"
          :thumb-labels="[$t('spotTrade.form.percent')]"
          @update:model-value="onSlider"
        />
        <div class="flex justify-between text-xs text-muted-foreground" aria-hidden="true">
          <span v-for="p in [0, 25, 50, 75, 100]" :key="p">{{ p }}%</span>
        </div>
      </div>

      <dl class="flex flex-col gap-1 text-xs text-muted-foreground">
        <div v-if="isLimit" class="flex justify-between">
          <dt>{{ $t('spotTrade.form.total') }}</dt>
          <dd class="num">{{ total ?? '—' }} {{ quote?.code }}</dd>
        </div>
        <div class="flex justify-between">
          <dt>{{ $t('spotTrade.form.minNotional') }}</dt>
          <dd class="num">{{ market.minNotional }} {{ quote?.code }}</dd>
        </div>
        <div class="flex justify-between">
          <dt>{{ $t('spotTrade.form.fees') }}</dt>
          <dd class="num">
            {{
              $t('spotTrade.form.feesValue', {
                maker: market.makerFeeBps / 100,
                taker: market.takerFeeBps / 100,
              })
            }}
          </dd>
        </div>
      </dl>

      <SharedFormError :message="issueText ?? message" />
      <p v-if="halted" class="text-xs text-warning" role="status">{{ $t('spotTrade.form.halted') }}</p>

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
            ? $t('spotTrade.form.sending')
            : $t(`spotTrade.form.submit.${side}`, { asset: base?.code ?? '' })
        }}
      </Button>
      <p v-else class="text-sm text-muted-foreground">{{ $t('spotTrade.form.signIn') }}</p>
    </form>
  </Card>
</template>
