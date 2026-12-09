/** Fraction digits of a decimal string such as `0.010` (3). */
export function decimalsOf(size: string): number {
  const dot = size.indexOf('.');
  return dot < 0 ? 0 : size.length - dot - 1;
}

/** Digits of a decimal string without the point, as a bigint (`0.010` -> 10n). */
function unscaled(size: string): bigint {
  return BigInt(size.replace('.', ''));
}

/** `count` x `size` as an exact decimal string with the size's fraction digits (EXC-12). */
export function scaleCount(count: string | bigint, size: string): string {
  const decimals = decimalsOf(size);
  const negative = BigInt(count) < 0n;
  const raw = (negative ? -BigInt(count) : BigInt(count)) * unscaled(size);
  const digits = raw.toString().padStart(decimals + 1, '0');
  const whole = decimals ? digits.slice(0, -decimals) : digits;
  const frac = decimals ? `.${digits.slice(-decimals)}` : '';
  return `${negative ? '-' : ''}${whole}${frac}`;
}
