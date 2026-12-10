<script setup lang="ts">
import { computed, ref } from 'vue';
import SharedFormError from '~/shared/components/form-error.vue';
import { useErrorMessage } from '~/core/api/composables/use-error-message';
import { Button } from '~/shared/ui/button';
import { Input } from '~/shared/ui/input';
import { formatStake, payoutPercent } from '../binary-format';
import { STAKE_PRESETS, type BinaryBook, type BinaryOrderRow, type BinaryRoundRow } from '../binary-types';
import { potentialPayout, stakeToMinor, usePlaceBinaryOrder } from '../composables/use-place-binary-order';

/**
 * XUI-3, BIN-10: the stake input (decimal text, parsed to minor units without `Number`), the
 * presets, the payout preview (BIN-22) and the Up / Down buttons. Orders are only placed on an
 * open round; the wallet and limit refusals come back as the API's coded errors.
 */
const props = defineProps<{
  round: BinaryRoundRow | null;
  book: BinaryBook;
  availableMinor: bigint;
  now: number;
}>();
const emit = defineEmits<{ placed: [order: BinaryOrderRow] }>();

const errorMessage = useErrorMessage('binary');
const stake = ref('10');
const placing = usePlaceBinaryOrder();
const lastSide = ref<'UP' | 'DOWN' | null>(null);

const stakeMinor = computed(() => stakeToMinor(stake.value));
const closed = computed(() => !props.round || Date.parse(props.round.locksAt) <= props.now);
const preview = computed(() =>
  props.round && stakeMinor.value !== null ? potentialPayout(stakeMinor.value, props.round.payoutRate) : null,
);

async function submit(side: 'UP' | 'DOWN') {
  if (!props.round) return;
  lastSide.value = side;
  const order = await placing.place({
    symbol: props.round.symbol,
    roundId: props.round.id,
    side,
    stakeText: stake.value,
    book: props.book,
    availableMinor: props.availableMinor,
  });
  if (order) {
    emit('placed', {
      ...order,
      payout: null,
      settledAt: null,
      roundStatus: props.round.status,
      locksAt: props.round.locksAt,
      settlesAt: props.round.settlesAt,
      openPrice: null,
      closePrice: null,
    });
  }
}
</script>

<template>
  <form class="flex flex-col gap-3 rounded-xl border border-border bg-card p-4" @submit.prevent>
    <label class="flex flex-col gap-1.5 text-sm font-semibold" for="binary-stake">
      {{ $t('binary.form.stake') }}
    </label>
    <Input
      id="binary-stake"
      v-model="stake"
      inputmode="decimal"
      autocomplete="off"
      class="num"
      :aria-invalid="stake !== '' && stakeMinor === null"
      data-testid="stake-input"
    />
    <div class="grid grid-cols-5 gap-1.5" role="group" :aria-label="$t('binary.form.presets')">
      <Button
        v-for="preset in STAKE_PRESETS"
        :key="preset"
        type="button"
        variant="outline"
        class="num px-0"
        :aria-pressed="stake === preset"
        @click="stake = preset"
      >
        {{ preset }}
      </Button>
    </div>
    <p class="text-xs text-muted-foreground" data-testid="payout-preview">
      <template v-if="round && preview !== null">
        {{
          $t('binary.form.preview', {
            percent: payoutPercent(round.payoutRate),
            payout: formatStake(preview),
          })
        }}
      </template>
      <template v-else>{{ $t('binary.form.previewEmpty') }}</template>
    </p>
    <div class="grid grid-cols-2 gap-2">
      <Button
        type="button"
        size="lg"
        class="bg-success text-success-foreground hover:bg-success/90"
        :disabled="closed || placing.submitting.value"
        data-testid="bet-up"
        @click="submit('UP')"
      >
        ▲ {{ $t('binary.side.up') }}
      </Button>
      <Button
        type="button"
        size="lg"
        class="bg-destructive text-destructive-foreground hover:bg-destructive/90"
        :disabled="closed || placing.submitting.value"
        data-testid="bet-down"
        @click="submit('DOWN')"
      >
        ▼ {{ $t('binary.side.down') }}
      </Button>
    </div>
    <SharedFormError :message="errorMessage(placing.failure.value)" />
  </form>
</template>
