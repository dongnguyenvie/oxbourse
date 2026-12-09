const NUMBER = /^\d+(\.\d+)?$/;

/** The integer of `text × 10^scale`, or `null` when the text is not a decimal or has more than `scale` fraction digits. */
export function parseScaled(text: string, scale: number): bigint | null {
  const t = text.trim();
  if (!NUMBER.test(t)) return null;
  const [whole = '0', frac = ''] = t.split('.');
  if (frac.length > scale) return null;
  return BigInt(whole + frac.padEnd(scale, '0'));
}

/** `value / 10^scale` as a decimal string with exactly `scale` fraction digits. */
export function formatScaled(value: bigint, scale: number): string {
  const negative = value < 0n;
  const digits = (negative ? -value : value).toString().padStart(scale + 1, '0');
  const whole = scale ? digits.slice(0, -scale) : digits;
  return `${negative ? '-' : ''}${whole}${scale ? `.${digits.slice(-scale)}` : ''}`;
}

/** A reason the margin dialog refuses before sending; the key is under `futuresPositions.margin.issues`. */
export type MarginIssue = 'AMOUNT_REQUIRED' | 'AMOUNT_INVALID' | 'NOT_ENOUGH';

/**
 * XUI-14: checks a margin amount on scaled integers only (XUI-7): a positive decimal with no more
 * fraction digits than the settle asset has, and, for an add, no more than the futures wallet's
 * available balance. The removable part (RSK-11) is the server's call: it answers
 * `INSUFFICIENT_MARGIN`.
 */
export function marginIssue(
  type: 'ADD' | 'REMOVE',
  amount: string,
  scale: number,
  availableMinor: bigint,
): MarginIssue | null {
  const text = amount.trim();
  if (!text) return 'AMOUNT_REQUIRED';
  const minor = parseScaled(text, scale);
  if (minor === null || minor <= 0n) return 'AMOUNT_INVALID';
  if (type === 'ADD' && minor > availableMinor) return 'NOT_ENOUGH';
  return null;
}
