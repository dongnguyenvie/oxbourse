import { toDisplay } from '@repo/core';

/** Fraction digits of USDT minor units (CPY-42: integers in strings). */
const USDT_SCALE = 6;

/** Minor units of USDT as a decimal string with two fraction digits, cut not rounded (XUI-7). */
export function usdt(minor: string): string {
  const full = toDisplay(BigInt(minor), USDT_SCALE);
  return full.slice(0, full.length - (USDT_SCALE - 2));
}

/** Basis points as a percent with two fraction digits (`1234` -> `12.34`). */
export function percent(bps: number): string {
  return (bps / 100).toFixed(2);
}

/** The sign of a minor-unit amount or a basis-point figure: `up`, `down` or `flat`. */
export function trend(value: string | number): 'up' | 'down' | 'flat' {
  const n = typeof value === 'number' ? value : BigInt(value);
  return n > 0 ? 'up' : n < 0 ? 'down' : 'flat';
}

export const LEADERBOARD_PERIODS = ['7d', '30d', '90d', 'all'] as const;
export const LEADERBOARD_SORTS = ['roi', 'pnl', 'mdd', 'winRate', 'aum', 'copiers'] as const;
export type LeaderboardPeriod = (typeof LEADERBOARD_PERIODS)[number];
export type LeaderboardSort = (typeof LEADERBOARD_SORTS)[number];
