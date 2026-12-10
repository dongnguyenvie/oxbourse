import { toDisplay } from '@repo/core';

const MINOR = /^\d+$/;

/** FCT-10: whether one top-up of `minor` is above the asset's per-request cap (minor units). */
export function isOverPerRequest(minor: bigint, perRequestMax: string): boolean {
  return minor > BigInt(perRequestMax);
}

export type FaucetLimitType = 'perRequest' | 'daily';

/**
 * FCT-10: which cap a `FAUCET_LIMIT_EXCEEDED` names: its `limitType`; without one, the
 * per-top-up refusal is the one whose `limit` is the asset's `perRequestMax`.
 */
export function limitKind(extras: Record<string, unknown>, perRequestMax: string): FaucetLimitType {
  if (extras.limitType === 'perRequest' || extras.limitType === 'daily') return extras.limitType;
  return extras.limit === perRequestMax ? 'perRequest' : 'daily';
}

/**
 * FCT-25: the extras of the refusal the API would give `minor`, or null when it is within both
 * caps. `leftToday` is null while unknown: the API then judges the daily total.
 */
export function overLimit(
  minor: bigint,
  caps: { perRequestMax: string; dailyMax: string },
  leftToday: string | null,
): { limitType: FaucetLimitType; limit: string; remaining: string } | null {
  if (isOverPerRequest(minor, caps.perRequestMax))
    return {
      limitType: 'perRequest',
      limit: caps.perRequestMax,
      remaining: leftToday ?? caps.perRequestMax,
    };
  if (leftToday !== null && minor > BigInt(leftToday))
    return { limitType: 'daily', limit: caps.dailyMax, remaining: leftToday };
  return null;
}

/** FCT-25: what the Max button fills: the smaller of the per-top-up cap and what is left today. */
export function maxTopup(perRequestMax: string, leftToday: string): bigint {
  const cap = BigInt(perRequestMax);
  const left = BigInt(leftToday);
  return left < cap ? left : cap;
}

/**
 * XUI-25: the `limit` and `remaining` extras of `FAUCET_LIMIT_EXCEEDED` are minor units; the
 * member reads them in coins at the asset's display decimals (XUI-7, XUI-30). An extra that is missing or is not a
 * digit string reads as a dash. `format` is the screen's amount formatter (`formatAssetAmount`,
 * XUI-30); the default writes every decimal of the scale.
 */
export function limitParams(
  extras: Record<string, unknown>,
  scale: number,
  code: string,
  format: (minor: bigint, scale: number, code: string) => string = (minor, s) => toDisplay(minor, s),
): { limit: string; remaining: string } {
  const coins = (value: unknown) =>
    typeof value === 'string' && MINOR.test(value) ? `${format(BigInt(value), scale, code)} ${code}` : '—';
  return { limit: coins(extras.limit), remaining: coins(extras.remaining) };
}
