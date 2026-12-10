<script setup lang="ts">
import { computed } from 'vue';
import { LeaderboardPeriod } from '@repo/core';
import type { LeadTrader } from '~/core/api/__generated__/member/models';
import { useFormat } from '~/shared/composables/use-format';
import { Card } from '~/shared/ui/card';
import { percent, trend, usdt } from '../copy-format';

/**
 * XUI-18 (CPY-43): profile, stats per computed period, trading days, copiers, AUM and the
 * 90-day equity chart. The chart is an SVG polyline with a text summary, never colour alone.
 */
const props = defineProps<{ trader: LeadTrader }>();
const fmt = useFormat();

const stats = computed(() =>
  Object.values(LeaderboardPeriod)
    .map((p) => props.trader.stats.find((s) => s.period === p))
    .filter((s): s is NonNullable<typeof s> => !!s),
);

const W = 600;
const H = 160;
const line = computed(() => {
  const pts = props.trader.equity.map((p) => Number(BigInt(p.equity)) / 1e6);
  if (pts.length < 2) return '';
  const min = Math.min(...pts);
  const span = Math.max(...pts) - min || 1;
  return pts
    .map(
      (v, i) =>
        `${((i / (pts.length - 1)) * W).toFixed(1)},${(H - 4 - ((v - min) / span) * (H - 8)).toFixed(1)}`,
    )
    .join(' ');
});
const first = computed(() => props.trader.equity[0]);
const last = computed(() => props.trader.equity[props.trader.equity.length - 1]);
const toneClass = (t: 'up' | 'down' | 'flat') =>
  t === 'up' ? 'text-success' : t === 'down' ? 'text-destructive' : '';
</script>

<template>
  <div class="flex flex-col gap-4">
    <Card class="flex flex-col gap-4 p-4">
      <div class="flex items-center gap-3">
        <span
          class="flex size-12 shrink-0 items-center justify-center rounded-full bg-primary text-lg font-bold text-primary-foreground"
          aria-hidden="true"
          >{{ trader.nickname.slice(0, 1).toUpperCase() }}</span
        >
        <div class="min-w-0">
          <h2 class="truncate text-xl font-bold">{{ trader.nickname }}</h2>
          <p class="text-xs text-muted-foreground">
            {{ $t('copyLeaderboard.leadSince', { date: fmt.date(trader.createdAt) }) }}
          </p>
        </div>
      </div>
      <p v-if="trader.bio" class="whitespace-pre-line text-sm">{{ trader.bio }}</p>
      <dl class="grid grid-cols-2 gap-4 sm:grid-cols-3 lg:grid-cols-6">
        <div>
          <dt class="text-xs text-muted-foreground">{{ $t('copyLeaderboard.aum') }}</dt>
          <dd class="font-mono font-semibold tabular-nums">{{ usdt(trader.aum) }}</dd>
        </div>
        <div>
          <dt class="text-xs text-muted-foreground">{{ $t('copyLeaderboard.copiers') }}</dt>
          <dd class="font-mono font-semibold tabular-nums">{{ trader.copiers }} / {{ trader.maxCopiers }}</dd>
        </div>
        <div>
          <dt class="text-xs text-muted-foreground">{{ $t('copyLeaderboard.tradingDays') }}</dt>
          <dd class="font-mono font-semibold tabular-nums">{{ trader.tradingDays }}</dd>
        </div>
        <div>
          <dt class="text-xs text-muted-foreground">{{ $t('copyLeaderboard.profitShare') }}</dt>
          <dd class="font-mono font-semibold tabular-nums">{{ percent(trader.profitShareBps) }}%</dd>
        </div>
        <div>
          <dt class="text-xs text-muted-foreground">{{ $t('copyLeaderboard.minCopy') }}</dt>
          <dd class="font-mono font-semibold tabular-nums">{{ usdt(trader.minCopyAmount) }}</dd>
        </div>
        <div>
          <dt class="text-xs text-muted-foreground">{{ $t('copyLeaderboard.computedAt') }}</dt>
          <dd class="text-sm">
            {{ trader.computedAt ? fmt.dateTime(trader.computedAt) : $t('copyLeaderboard.notComputed') }}
          </dd>
        </div>
      </dl>
    </Card>

    <Card class="p-4">
      <h3 class="mb-3 font-semibold">{{ $t('copyLeaderboard.statsTitle') }}</h3>
      <p v-if="!stats.length" class="text-sm text-muted-foreground">{{ $t('copyLeaderboard.noStats') }}</p>
      <div v-else class="overflow-x-auto">
        <table class="w-full text-sm">
          <thead>
            <tr class="text-left text-xs text-muted-foreground">
              <th class="py-1 pr-3 font-normal">{{ $t('copyLeaderboard.periodLabel') }}</th>
              <th class="py-1 pr-3 text-right font-normal">{{ $t('copyLeaderboard.roi') }}</th>
              <th class="py-1 pr-3 text-right font-normal">{{ $t('copyLeaderboard.pnl') }}</th>
              <th class="py-1 pr-3 text-right font-normal">{{ $t('copyLeaderboard.mdd') }}</th>
              <th class="py-1 text-right font-normal">{{ $t('copyLeaderboard.winRate') }}</th>
            </tr>
          </thead>
          <tbody>
            <tr v-for="s in stats" :key="s.period">
              <td class="py-1 pr-3">{{ $t(`copyLeaderboard.period.${s.period}`) }}</td>
              <td class="py-1 pr-3 text-right font-mono tabular-nums" :class="toneClass(trend(s.roiBps))">
                {{ trend(s.roiBps) === 'up' ? '+' : '' }}{{ percent(s.roiBps) }}%
              </td>
              <td class="py-1 pr-3 text-right font-mono tabular-nums" :class="toneClass(trend(s.pnl))">
                {{ trend(s.pnl) === 'up' ? '+' : '' }}{{ usdt(s.pnl) }}
              </td>
              <td class="py-1 pr-3 text-right font-mono tabular-nums">{{ percent(s.mddBps) }}%</td>
              <td class="py-1 text-right font-mono tabular-nums">{{ percent(s.winRateBps) }}%</td>
            </tr>
          </tbody>
        </table>
      </div>
    </Card>

    <Card class="p-4">
      <h3 class="mb-3 font-semibold">{{ $t('copyLeaderboard.equityTitle') }}</h3>
      <p v-if="!line" class="text-sm text-muted-foreground">{{ $t('copyLeaderboard.noEquity') }}</p>
      <template v-else>
        <svg
          :viewBox="`0 0 ${W} ${H}`"
          class="h-40 w-full text-primary"
          preserveAspectRatio="none"
          role="img"
          :aria-label="$t('copyLeaderboard.equityTitle')"
        >
          <polyline
            :points="line"
            fill="none"
            stroke="currentColor"
            stroke-width="2"
            vector-effect="non-scaling-stroke"
          />
        </svg>
        <p class="mt-2 flex justify-between font-mono text-xs tabular-nums text-muted-foreground">
          <span>{{ first?.day }} · {{ first ? usdt(first.equity) : '' }}</span>
          <span>{{ last?.day }} · {{ last ? usdt(last.equity) : '' }}</span>
        </p>
      </template>
    </Card>
  </div>
</template>
