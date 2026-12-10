/** The quote asset (USDT) has 6 decimals: the API carries minor units as digits (BIN-1, XAD-24). */
const DECIMALS = 6;

/** Minor units as digits (`1500000`, `-250000`) → `1.5`, `-0.25`; no trailing zeros, grouped thousands. */
export function formatMinor(value: string): string {
  const negative = value.startsWith('-');
  const digits = (negative ? value.slice(1) : value).padStart(DECIMALS + 1, '0');
  const whole = digits.slice(0, -DECIMALS).replace(/\B(?=(\d{3})+(?!\d))/g, ',');
  const fraction = digits.slice(-DECIMALS).replace(/0+$/, '');
  return `${negative ? '-' : ''}${whole}${fraction ? `.${fraction}` : ''}`;
}

/** `12.5` → `12500000`; null when the text is not a non-negative amount with at most 6 decimals. */
export function parseMinor(text: string): string | null {
  const match = /^(\d{1,30})(?:\.(\d{1,6}))?$/.exec(text.trim());
  if (!match) return null;
  const minor = `${match[1]}${(match[2] ?? '').padEnd(DECIMALS, '0')}`.replace(/^0+(?=\d)/, '');
  return minor;
}

/** A decimal string without trailing zeros, never through a float (EXC-12): `65000.10` → `65000.1`. */
export function formatDecimal(value: string): string {
  return value.includes('.') ? value.replace(/0+$/, '').replace(/\.$/, '') : value;
}
