/**
 * Chain amounts (WAL-2): the API carries integers in the chain's smallest unit; staff read and
 * type them in whole units of the token (`decimals` places). BigInt only, never a float.
 */

/** `1500000` with 6 decimals → `1.5`. */
export function formatUnits(raw: string, decimals: number): string {
  const digits = raw.replace(/^0+(?=\d)/, '');
  if (decimals <= 0) return digits;
  const padded = digits.padStart(decimals + 1, '0');
  const whole = padded.slice(0, -decimals);
  const fraction = padded.slice(-decimals).replace(/0+$/, '');
  return fraction ? `${whole}.${fraction}` : whole;
}

/** `1.5` with 6 decimals → `1500000`; `null` for anything that is not an exact amount. */
export function parseUnits(text: string, decimals: number): string | null {
  const match = /^(\d{1,39})(?:\.(\d+))?$/.exec(text.trim());
  if (!match) return null;
  const fraction = match[2] ?? '';
  if (fraction.length > decimals) return null;
  const raw = (
    BigInt(match[1]!) * 10n ** BigInt(decimals) +
    BigInt(fraction.padEnd(decimals, '0') || '0')
  ).toString();
  return raw.length <= 39 ? raw : null;
}
