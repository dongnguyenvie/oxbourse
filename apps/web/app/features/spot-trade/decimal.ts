/**
 * Decimal strings as scaled integers (EXC-12, XUI-7): no `Number`, no float. A text is digits
 * with an optional fraction; `parseScaled` returns the integer of `text × 10^scale`, or `null`
 * when the text is not a number or has more fraction digits than `scale`.
 */
import { fromDisplay, toDisplay } from '@repo/core';

const NUMBER = /^\d+(\.\d+)?$/;

/** Fraction digits as written, `0.010` is 3: the display scale of a filter (core's counts significant digits only). */
export function decimalsOf(size: string): number {
  const dot = size.indexOf('.');
  return dot < 0 ? 0 : size.length - dot - 1;
}

export function parseScaled(text: string, scale: number): bigint | null {
  const t = text.trim();
  if (!NUMBER.test(t) || decimalsOf(t) > scale) return null;
  return fromDisplay(t, scale);
}

/** `value / 10^scale` as a decimal string with exactly `scale` fraction digits (core `toDisplay`). */
export const formatScaled = toDisplay;

export const pow10 = (n: number): bigint => 10n ** BigInt(n);

/** The multiple of `step` (a decimal string) at or below `value` (`scale` decimals), formatted at the step's decimals. */
export function floorToStep(value: bigint, scale: number, step: string): string {
  const stepScale = decimalsOf(step);
  const common = Math.max(scale, stepScale);
  const v = value * pow10(common - scale);
  const s = parseScaled(step, stepScale)! * pow10(common - stepScale);
  if (s <= 0n) return formatScaled(0n, stepScale);
  const floored = (v / s) * s;
  return formatScaled(floored / pow10(common - stepScale), stepScale);
}

/** `price × quantity` as an exact decimal string, or `null` when either is not a number. */
export function notionalOf(price: string, quantity: string): string | null {
  const ps = decimalsOf(price.trim());
  const qs = decimalsOf(quantity.trim());
  const p = parseScaled(price, ps);
  const q = parseScaled(quantity, qs);
  if (p === null || q === null) return null;
  return formatScaled(p * q, ps + qs);
}

/** Compares two decimal strings exactly: negative, zero or positive. */
export function compareDecimal(a: string, b: string): number {
  const scale = Math.max(decimalsOf(a), decimalsOf(b));
  const x = parseScaled(a, scale);
  const y = parseScaled(b, scale);
  if (x === null || y === null) return 0;
  return x === y ? 0 : x < y ? -1 : 1;
}
