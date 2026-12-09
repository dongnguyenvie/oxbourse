import { useI18n } from '#imports';
import { formatDuration } from '~/shared/utils/format-duration';

/**
 * ENG-143, ENG-144: the one place the web formats dates and durations, in the
 * current UI language. Moments (sent at, signed in at, ends at) show in the
 * viewer's own time zone; a calendar day stored as UTC midnight (a legal
 * document's publish date, a metrics day) goes through `calendarDate`, which
 * formats in UTC so it never moves to the day before. A missing value is ''.
 */
type DateInput = string | number | Date | null | undefined;

const RELATIVE_UNITS: [Intl.RelativeTimeFormatUnit, number][] = [
  ['day', 24 * 60 * 60 * 1000],
  ['hour', 60 * 60 * 1000],
  ['minute', 60 * 1000],
];

export function useFormat() {
  const { locale } = useI18n();
  const cache = new Map<string, Intl.DateTimeFormat>();

  function format(value: DateInput, options: Intl.DateTimeFormatOptions): string {
    if (value === null || value === undefined || value === '') return '';
    const key = `${locale.value}|${JSON.stringify(options)}`;
    let formatter = cache.get(key);
    if (!formatter) {
      formatter = new Intl.DateTimeFormat(locale.value, options);
      cache.set(key, formatter);
    }
    return formatter.format(new Date(value));
  }

  return {
    /** "Oct 20, 2026" (`long`: "October 20, 2026"). */
    date: (value: DateInput, style: 'medium' | 'long' = 'medium') => format(value, { dateStyle: style }),
    /** "Oct 20, 2026, 9:30 AM". */
    dateTime: (value: DateInput) => format(value, { dateStyle: 'medium', timeStyle: 'short' }),
    /** "9:30 AM". */
    time: (value: DateInput) => format(value, { hour: 'numeric', minute: '2-digit' }),
    /** A calendar day stored as UTC midnight, formatted in UTC. */
    calendarDate: (value: DateInput, options: Intl.DateTimeFormatOptions = { dateStyle: 'long' }) =>
      format(value, { ...options, timeZone: 'UTC' }),
    /** Any other shape (a weekday, "20 Oct") in the viewer's time zone. */
    custom: format,
    /** "3 hours ago", "yesterday"; minutes at the least. */
    relative: (value: DateInput, now: number = Date.now()) => {
      if (value === null || value === undefined || value === '') return '';
      const elapsed = now - new Date(value).getTime();
      const [unit, size] =
        RELATIVE_UNITS.find(([, ms]) => elapsed >= ms) ?? RELATIVE_UNITS[RELATIVE_UNITS.length - 1]!;
      return new Intl.RelativeTimeFormat(locale.value, { numeric: 'auto' }).format(
        -Math.floor(elapsed / size),
        unit,
      );
    },
    duration: formatDuration,
  };
}
