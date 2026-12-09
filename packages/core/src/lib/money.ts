// Money helpers (EXC-10, EXC-11, EXC-12, LED-52): amounts are bigint minor units, JSON carries
// them as strings, and nothing here goes through `Number`. Mirrors `oxb_kernel_money` in
// apps/rust-api (`to_display` / `from_display`, `Rounding`, `Price::on_tick`).

/** Direction a value rounds to the asset's minor unit (EXC-11). */
export const Rounding = {
  /** Toward positive infinity: fees and losses, what a member pays. */
  Up: 'up',
  /** Toward negative infinity: payouts and credits, what a member receives. */
  Down: 'down',
} as const;
export type Rounding = (typeof Rounding)[keyof typeof Rounding];

/** The largest asset scale (decimals of a minor unit), as in Rust `Scale::MAX`. */
export const MONEY_MAX_SCALE = 36;

const INTEGER = /^-?\d+$/;
const DECIMAL = /^(-?)(\d+)(?:\.(\d+))?$/;

function checkScale(scale: number): void {
  if (!Number.isInteger(scale) || scale < 0 || scale > MONEY_MAX_SCALE) {
    throw new RangeError(`invalid asset scale ${scale}`);
  }
}

/** Parses a JSON amount (a string of minor units, `"-1500000"`). */
export function parseMinor(text: string): bigint {
  if (!INTEGER.test(text)) throw new SyntaxError(`invalid minor-unit amount "${text}"`);
  return BigInt(text);
}

/** The JSON string of an amount in minor units. */
export function formatMinor(minor: bigint): string {
  return minor.toString();
}

/** Minor units as a display string with exactly `scale` decimals (`1500000n`, 6 → `"1.500000"`). */
export function toDisplay(minor: bigint, scale: number): string {
  checkScale(scale);
  const negative = minor < 0n;
  const digits = (negative ? -minor : minor).toString().padStart(scale + 1, '0');
  const int = digits.slice(0, digits.length - scale);
  const frac = digits.slice(digits.length - scale);
  return `${negative ? '-' : ''}${int}${scale === 0 ? '' : `.${frac}`}`;
}

/**
 * Parses a display string (`"1.5"`) at `scale` into minor units, exactly. More decimals than
 * `scale` throws, unless `rounding` is given (a user typing a fee estimate, a payout preview).
 * `fromDisplay(toDisplay(m, s), s) === m` for every amount.
 */
export function fromDisplay(text: string, scale: number, rounding?: Rounding): bigint {
  checkScale(scale);
  const match = DECIMAL.exec(text.trim());
  if (!match) throw new SyntaxError(`invalid decimal "${text}"`);
  const [, sign = '', int = '', rawFrac = ''] = match;
  const frac = rawFrac.replace(/0+$/, '');
  const kept = frac.slice(0, scale);
  const dropped = frac.slice(scale);
  if (dropped && !rounding) throw new RangeError(`"${text}" has more than ${scale} decimals`);
  let magnitude = BigInt(int + kept.padEnd(scale, '0'));
  const negative = sign === '-';
  if (dropped) {
    // Truncation moved a negative value up and a positive one down; correct for the direction.
    const awayFromZero = negative ? rounding === Rounding.Down : rounding === Rounding.Up;
    if (awayFromZero) magnitude += 1n;
  }
  return negative ? -magnitude : magnitude;
}

/** True when `price` (decimal string) is a positive whole multiple of `tick` (EXC-10). */
export function isOnTick(price: string, tick: string): boolean {
  const scale = Math.max(decimalsOf(price), decimalsOf(tick));
  const p = fromDisplay(price, scale);
  const t = fromDisplay(tick, scale);
  return p > 0n && t > 0n && p % t === 0n;
}

function decimalsOf(text: string): number {
  const match = DECIMAL.exec(text.trim());
  if (!match) throw new SyntaxError(`invalid decimal "${text}"`);
  return (match[3] ?? '').replace(/0+$/, '').length;
}
