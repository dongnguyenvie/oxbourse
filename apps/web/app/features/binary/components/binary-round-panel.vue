<script setup lang="ts">
import { computed } from 'vue';
import { Badge } from '~/shared/ui/badge';
import { countdown, formatPrice, formatStake, payoutPercent } from '../binary-format';
import type { BinaryRoundRow } from '../binary-types';

/**
 * XUI-3: the round that takes bets (countdown to lock, payout, stake totals) and the live round
 * (open price = the strike, countdown to settle). `now` is the screen's ticking clock.
 */
const props = defineProps<{ open: BinaryRoundRow | null; live: BinaryRoundRow | null; now: number }>();

const toLock = computed(() => (props.open ? Date.parse(props.open.locksAt) - props.now : 0));
const toSettle = computed(() => (props.live ? Date.parse(props.live.settlesAt) - props.now : 0));
</script>

<template>
  <div class="grid gap-3 sm:grid-cols-2">
    <section
      class="flex min-h-40 flex-col gap-2 rounded-xl border border-border bg-card p-4"
      data-testid="open-round"
    >
      <header class="flex items-center justify-between gap-2">
        <h2 class="text-sm font-semibold">{{ $t('binary.round.open') }}</h2>
        <Badge v-if="open" variant="soft" tone="success">
          {{ $t('binary.round.payout', { percent: payoutPercent(open.payoutRate) }) }}
        </Badge>
      </header>
      <template v-if="open">
        <p class="font-mono text-3xl font-bold tabular-nums" data-testid="lock-countdown">
          {{ countdown(toLock) }}
        </p>
        <p class="text-xs text-muted-foreground">{{ $t('binary.round.locksIn') }}</p>
        <dl class="mt-1 grid grid-cols-2 gap-2 text-xs">
          <div>
            <dt class="text-success">▲ {{ $t('binary.side.up') }}</dt>
            <dd class="num">{{ formatStake(open.upStake) }}</dd>
          </div>
          <div>
            <dt class="text-destructive">▼ {{ $t('binary.side.down') }}</dt>
            <dd class="num">{{ formatStake(open.downStake) }}</dd>
          </div>
        </dl>
      </template>
      <p v-else class="text-sm text-muted-foreground">{{ $t('binary.round.none') }}</p>
    </section>

    <section
      class="flex min-h-40 flex-col gap-2 rounded-xl border border-border bg-card p-4"
      data-testid="live-round"
    >
      <header class="flex items-center justify-between gap-2">
        <h2 class="text-sm font-semibold">{{ $t('binary.round.live') }}</h2>
        <Badge v-if="live" variant="soft" tone="accent">{{ $t(`binary.round.status.${live.status}`) }}</Badge>
      </header>
      <template v-if="live">
        <p class="font-mono text-3xl font-bold tabular-nums" data-testid="settle-countdown">
          {{ countdown(toSettle) }}
        </p>
        <p class="text-xs text-muted-foreground">{{ $t('binary.round.settlesIn') }}</p>
        <p class="mt-1 text-xs text-muted-foreground">
          {{ $t('binary.round.strike') }}
          <span class="font-mono font-semibold tabular-nums text-foreground" data-testid="strike">
            {{ formatPrice(live.openPrice) }}
          </span>
        </p>
      </template>
      <p v-else class="text-sm text-muted-foreground">{{ $t('binary.round.noneLive') }}</p>
    </section>
  </div>
</template>
