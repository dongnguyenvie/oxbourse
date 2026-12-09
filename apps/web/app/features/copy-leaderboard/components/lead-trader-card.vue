<script setup lang="ts">
import { NuxtLink } from '#components';
import type { LeaderboardEntry } from '~/core/api/__generated__/member/models';
import { Card } from '~/shared/ui/card';
import { percent, trend, usdt } from '../copy-format';

/**
 * XUI-18: one leaderboard card (the `#copy` mockup): initial, nickname, copiers and profit share,
 * ROI and PnL of the chosen period, MDD, win rate and AUM. The sign of ROI and PnL is also text.
 */
defineProps<{ entry: LeaderboardEntry; period: string; to: string }>();

const toneClass = (t: 'up' | 'down' | 'flat') =>
  t === 'up' ? 'text-success' : t === 'down' ? 'text-destructive' : '';
const signed = (value: string, t: 'up' | 'down' | 'flat') => (t === 'up' ? `+${value}` : value);
</script>

<template>
  <Card class="p-4">
    <NuxtLink :to="to" class="flex flex-col gap-3">
      <div class="flex items-center gap-3">
        <span
          class="flex size-9 shrink-0 items-center justify-center rounded-full bg-primary font-bold text-primary-foreground"
          aria-hidden="true"
          >{{ entry.nickname.slice(0, 1).toUpperCase() }}</span
        >
        <div class="min-w-0">
          <p class="truncate font-semibold">{{ entry.nickname }}</p>
          <p class="text-xs text-muted-foreground">
            {{ $t('copyLeaderboard.copiersCount', { count: entry.copiers }) }} ·
            {{ $t('copyLeaderboard.share', { percent: percent(entry.profitShareBps) }) }}
          </p>
        </div>
      </div>
      <div class="flex items-end justify-between">
        <div>
          <p class="text-xs text-muted-foreground">
            {{ $t('copyLeaderboard.roiPeriod', { period: $t(`copyLeaderboard.period.${period}`) }) }}
          </p>
          <p class="font-mono text-xl font-semibold tabular-nums" :class="toneClass(trend(entry.roiBps))">
            {{ signed(percent(entry.roiBps), trend(entry.roiBps)) }}%
          </p>
        </div>
        <div class="text-right">
          <p class="text-xs text-muted-foreground">{{ $t('copyLeaderboard.pnl') }}</p>
          <p class="font-mono tabular-nums" :class="toneClass(trend(entry.pnl))">
            {{ signed(usdt(entry.pnl), trend(entry.pnl)) }}
          </p>
        </div>
      </div>
      <dl class="grid grid-cols-3 gap-2 text-xs">
        <div>
          <dt class="text-muted-foreground">{{ $t('copyLeaderboard.mdd') }}</dt>
          <dd class="font-mono tabular-nums">{{ percent(entry.mddBps) }}%</dd>
        </div>
        <div>
          <dt class="text-muted-foreground">{{ $t('copyLeaderboard.winRate') }}</dt>
          <dd class="font-mono tabular-nums">{{ percent(entry.winRateBps) }}%</dd>
        </div>
        <div>
          <dt class="text-muted-foreground">{{ $t('copyLeaderboard.aum') }}</dt>
          <dd class="font-mono tabular-nums">{{ usdt(entry.aum) }}</dd>
        </div>
      </dl>
    </NuxtLink>
  </Card>
</template>
