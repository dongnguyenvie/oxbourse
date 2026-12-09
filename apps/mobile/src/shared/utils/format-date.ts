import i18n from 'i18next';

/** ENG-153: the date shapes the app shows; every one is rendered in the app language. */
const DATE_STYLES = {
  /** "1 Nov 2026" */
  short: { day: 'numeric', month: 'short', year: 'numeric' },
  /** "1 November 2026" */
  long: { day: 'numeric', month: 'long', year: 'numeric' },
  /** "Sat, 1 November 2026" */
  full: { weekday: 'long', day: 'numeric', month: 'long', year: 'numeric' },
  /** "1 Nov" */
  dayMonth: { day: 'numeric', month: 'short' },
  /** "Sat" */
  weekday: { weekday: 'short' },
} as const satisfies Record<string, Intl.DateTimeFormatOptions>;

export type DateStyle = keyof typeof DATE_STYLES;

const format = (iso: string | Date, options: Intl.DateTimeFormatOptions) =>
  new Intl.DateTimeFormat(i18n.language, options).format(new Date(iso));

/** A date in the app language; `style` defaults to `short`. */
export function formatDate(iso: string | Date, style: DateStyle = 'short'): string {
  return format(iso, DATE_STYLES[style]);
}

/** "1 Nov 2026, 14:05" in the app language. */
export function formatDateTime(iso: string | Date): string {
  return format(iso, { dateStyle: 'medium', timeStyle: 'short' });
}

/** "14:05" in the app language. */
export function formatTime(iso: string | Date): string {
  return format(iso, { hour: '2-digit', minute: '2-digit' });
}
