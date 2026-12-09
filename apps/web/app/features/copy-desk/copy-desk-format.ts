import { ErrorCode, formatMinor, fromDisplay, toDisplay } from '@repo/core';
import { apiFailure, type ApiFailure } from '~/core/api/api-errors';

/** Fraction digits of USDT minor units (CPY-10: integers in strings). */
export const USDT_SCALE = 6;

/** Digits with an optional fraction. */
const DECIMAL = /^\d+(\.\d+)?$/;

/** Minor units of USDT as a decimal string with two fraction digits, cut not rounded (XUI-7). */
export function usdt(minor: string): string {
  const value = BigInt(minor);
  const negative = value < 0n;
  const full = toDisplay(negative ? -value : value, USDT_SCALE);
  const text = full.slice(0, full.length - (USDT_SCALE - 2));
  return negative ? `-${text}` : text;
}

/** Basis points as a percent with two fraction digits (`1234` -> `12.34`). */
export function percent(bps: number): string {
  return (bps / 100).toFixed(2);
}

/** The sign of a minor-unit amount: `up`, `down` or `flat`. */
export function trend(minor: string): 'up' | 'down' | 'flat' {
  const n = BigInt(minor);
  return n > 0n ? 'up' : n < 0n ? 'down' : 'flat';
}

/**
 * A typed USDT decimal as minor units in a string, never through `Number` (XUI-7); `null` for
 * text that is not a positive amount of at most six decimals.
 */
export function parseUsdt(text: string): string | null {
  const t = text.trim();
  if (!DECIMAL.test(t) || (t.split('.')[1]?.length ?? 0) > USDT_SCALE) return null;
  const minor = fromDisplay(t, USDT_SCALE);
  return minor > 0n ? formatMinor(minor) : null;
}

/**
 * A typed percent as basis points: whole numbers or up to two decimals; empty is 0 (off);
 * `null` when not a number or above `maxBps`.
 */
export function parsePercent(text: string, maxBps: number): number | null {
  const t = text.trim();
  if (t === '') return 0;
  if (!DECIMAL.test(t) || (t.split('.')[1]?.length ?? 0) > 2) return null;
  const [whole = '0', frac = ''] = t.split('.');
  const bps = Number(whole) * 100 + Number(frac.padEnd(2, '0'));
  return bps <= maxBps ? bps : null;
}

/** A refused field as a failure the form shows. */
export const invalid = (): ApiFailure => apiFailure(ErrorCode.INVALID_REQUEST);

export const COPY_MODES = ['fixed_amount', 'fixed_ratio'] as const;
export const MAX_FOLLOW_LEVERAGE = 125;
export const MAX_TAKE_PROFIT_BPS = 100_000;
export const MAX_STOP_LOSS_BPS = 10_000;
export const MAX_LOSS_BPS = 10_000;
