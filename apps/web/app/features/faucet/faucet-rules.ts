import { toDisplay } from '@repo/core';

const MINOR = /^\d+$/;

/** FCT-10: whether one top-up of `minor` is above the asset's per-request cap (minor units). */
export function isOverPerRequest(minor: bigint, perRequestMax: string): boolean {
  return minor > BigInt(perRequestMax);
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
