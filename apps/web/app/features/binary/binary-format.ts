import { toDisplay } from '@repo/core';
import { QUOTE_SCALE } from './binary-types';

/** Minor units as digits → `1,234.5` (no trailing zeros, grouped thousands), through `bigint`. */
export function formatStake(minor: string | bigint, scale = QUOTE_SCALE): string {
  const text = toDisplay(BigInt(minor), scale);
  const [whole = '0', frac = ''] = text.split('.');
  const sign = whole.startsWith('-') ? '-' : '';
  const grouped = whole.replace('-', '').replace(/\B(?=(\d{3})+(?!\d))/g, ',');
  const trimmed = frac.replace(/0+$/, '');
  return `${sign}${grouped}${trimmed ? `.${trimmed}` : ''}`;
}

/** `0.8500` → `85` (percent without trailing zeros), by string, never a float. */
export function payoutPercent(rate: string): string {
  const [whole = '0', frac = ''] = rate.split('.');
  const digits = `${whole}${frac.padEnd(2, '0').slice(0, 2)}${frac.slice(2).replace(/0+$/, '') ? `.${frac.slice(2)}` : ''}`;
  return digits.replace(/^0+(?=\d)/, '');
}

/** Milliseconds left → `m:ss`, never below `0:00`. */
export function countdown(msLeft: number): string {
  const total = Math.max(0, Math.ceil(msLeft / 1000));
  const minutes = Math.floor(total / 60);
  return `${minutes}:${String(total % 60).padStart(2, '0')}`;
}

/** Decimals an index price shows on the binary screen (XUI-30): every row lines up. */
export const INDEX_PRICE_DECIMALS = 2;

/**
 * An index price as the API sends it (decimal string without trailing zeros) → grouped text at
 * {@link INDEX_PRICE_DECIMALS}, cut, never a float: `64051.9` → `64,051.90`. Missing → `–`.
 */
export function formatPrice(price: string | null | undefined): string {
  if (!price) return '–';
  const [whole = '0', frac = ''] = price.split('.');
  const fixed = frac.padEnd(INDEX_PRICE_DECIMALS, '0').slice(0, INDEX_PRICE_DECIMALS);
  return `${whole.replace(/\B(?=(\d{3})+(?!\d))/g, ',')}.${fixed}`;
}
