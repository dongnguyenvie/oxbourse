// XUI-30: how an amount reads on screen. Ledger amounts carry the asset scale (18 decimals for
// ETH), which is the precision of the book, not of the screen: a balance shows at most the
// asset's display decimals, cut toward zero (never more than the member holds), trailing zeros
// trimmed down to two, thousands grouped. Pure string and bigint work, never `Number` (EXC-12).
// No `~` import, so `node --test` loads it as is.

/** Display decimals of the assets the exchange lists (XUI-30); any other shows up to 8. */
export const ASSET_DISPLAY_DECIMALS: Readonly<Record<string, number>> = {
  USDT: 2,
  USDC: 2,
  BTC: 6,
  ETH: 6,
};

/** Display decimals of an asset that is not in the table. */
export const DEFAULT_DISPLAY_DECIMALS = 8;

/** Trailing zeros are trimmed down to this many decimals. */
export const MIN_DISPLAY_DECIMALS = 2;

/** The decimals an asset shows: its table entry or the default, never more than its scale. */
export function displayDecimals(code: string, scale: number): number {
  return Math.min(scale, ASSET_DISPLAY_DECIMALS[code.toUpperCase()] ?? DEFAULT_DISPLAY_DECIMALS);
}

/** `1234567` → `1,234,567` (digits only). */
export function groupThousands(digits: string): string {
  return digits.replace(/\B(?=(\d{3})+(?!\d))/g, ',');
}

export interface FormatAmountOptions {
  /** The most decimals shown (default: all of `scale`). */
  decimals?: number;
  /** Trailing zeros are kept down to this many decimals (default 2, at most `decimals`). */
  minDecimals?: number;
  /** Group thousands with `,` (default true). */
  grouped?: boolean;
}

/**
 * Minor units at `scale` → display text. Cuts toward zero at `decimals`; a non-zero amount that
 * cuts to zero reads `<0.000001` (one unit of the last shown decimal), so dust is never `0.00`.
 * `formatAmount(1000000000000000000n, 18, { decimals: 6 })` → `1.00`.
 */
export function formatAmount(
  minor: bigint | string,
  scale: number,
  options: FormatAmountOptions = {},
): string {
  const value = typeof minor === 'bigint' ? minor : BigInt(minor);
  const decimals = Math.max(0, Math.min(options.decimals ?? scale, scale));
  const minDecimals = Math.min(options.minDecimals ?? MIN_DISPLAY_DECIMALS, decimals);
  const grouped = options.grouped ?? true;
  const negative = value < 0n;
  const magnitude = negative ? -value : value;
  const cut = magnitude / 10n ** BigInt(scale - decimals);
  if (cut === 0n && magnitude !== 0n) {
    const unit = decimals === 0 ? '1' : `0.${'0'.repeat(decimals - 1)}1`;
    return `${negative ? '>-' : '<'}${unit}`;
  }
  const digits = cut.toString().padStart(decimals + 1, '0');
  const whole = digits.slice(0, digits.length - decimals);
  let frac = digits.slice(digits.length - decimals);
  while (frac.length > minDecimals && frac.endsWith('0')) frac = frac.slice(0, -1);
  const sign = negative && cut !== 0n ? '-' : '';
  return `${sign}${grouped ? groupThousands(whole) : whole}${frac ? `.${frac}` : ''}`;
}

/** An asset amount at the asset's display decimals: `formatAssetAmount(10n ** 18n, 18, 'ETH')` → `1.00`. */
export function formatAssetAmount(minor: bigint | string, scale: number, code: string): string {
  return formatAmount(minor, scale, { decimals: displayDecimals(code, scale) });
}

/**
 * A decimal string as the API sends prices (`"97123.4"`) → `97,123.4`, grouped; at most
 * `decimals` decimals (cut), trailing zeros trimmed down to `minDecimals`. Not a number: `–`.
 */
export function formatDecimal(
  text: string | null | undefined,
  options: { decimals?: number; minDecimals?: number } = {},
): string {
  if (!text) return '–';
  const match = /^(-?)(\d+)(?:\.(\d+))?$/.exec(text.trim());
  if (!match) return '–';
  const [, sign = '', whole = '0', rawFrac = ''] = match;
  let frac = options.decimals === undefined ? rawFrac : rawFrac.slice(0, options.decimals);
  const minDecimals = Math.min(options.minDecimals ?? 0, options.decimals ?? Number.POSITIVE_INFINITY);
  frac = frac.padEnd(minDecimals, '0');
  while (frac.length > minDecimals && frac.endsWith('0')) frac = frac.slice(0, -1);
  return `${sign}${groupThousands(whole.replace(/^0+(?=\d)/, ''))}${frac ? `.${frac}` : ''}`;
}

/**
 * The value of `minor` units of an asset at `scale`, priced at `price` (a decimal string, quote
 * per base), in minor units of the quote at `quoteScale`, cut toward zero: the estimate of a
 * balance in USDT (XUI-30). `null` price → `null`.
 */
export function valueInQuote(
  minor: bigint,
  scale: number,
  price: string | null | undefined,
  quoteScale: number,
): bigint | null {
  if (!price) return null;
  const match = /^(\d+)(?:\.(\d+))?$/.exec(price.trim());
  if (!match) return null;
  const [, whole = '0', frac = ''] = match;
  const priceUnits = BigInt(`${whole}${frac}`);
  return (minor * priceUnits * 10n ** BigInt(quoteScale)) / 10n ** BigInt(scale + frac.length);
}

/** One holding for {@link estimateValue}: an amount in minor units of an asset. */
export interface Holding {
  assetId: string;
  code: string;
  scale: number;
  minor: bigint;
}

/**
 * The estimated value of holdings in a quote asset (XUI-30): the quote at face value, any other
 * asset at its last price in that quote (`priceOf`). A holding with no price is left out and
 * `partial` says so, so the screen can mark the total as incomplete.
 */
export function estimateValue(
  holdings: readonly Holding[],
  quote: { code: string; scale: number },
  priceOf: (assetId: string) => string | null | undefined,
): { minor: bigint; partial: boolean } {
  let minor = 0n;
  let partial = false;
  for (const h of holdings) {
    if (h.minor === 0n) continue;
    const value =
      h.code === quote.code
        ? valueInQuote(h.minor, h.scale, '1', quote.scale)
        : valueInQuote(h.minor, h.scale, priceOf(h.assetId), quote.scale);
    if (value === null) partial = true;
    else minor += value;
  }
  return { minor, partial };
}
