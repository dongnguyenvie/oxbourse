import { dayjs } from './dayjs';

/** Calendar values have no timezone. Date objects below are storage adapters,
 * anchored in UTC for the database date/time columns — they do not represent local instants. */
export const DATE_ONLY_FORMAT = 'YYYY-MM-DD';

export const MINUTE_MS = 60 * 1000;
export const HOUR_MS = 60 * MINUTE_MS;
export const DAY_MS = 24 * HOUR_MS;

/**
 * ENG-89: the zone that owns the day of global batches (admin metrics).
 * Member quotas and anything a member reads as "their day" use the member's own zone.
 */
export const PRODUCT_TIME_ZONE = 'Asia/Ho_Chi_Minh';
const DATE_PATTERN = /^\d{4}-\d{2}-\d{2}$/;
const TIME_PATTERN = /^(?:[01]\d|2[0-3]):[0-5]\d(?::[0-5]\d)?$/;
const INSTANT_PATTERN =
  /^(\d{4}-\d{2}-\d{2})T((?:[01]\d|2[0-3]):[0-5]\d:[0-5]\d)(?:\.\d{1,3})?(Z|[+-](?:[01]\d|2[0-3]):[0-5]\d)$/;

export function isValidDateOnly(value: unknown): value is string {
  return (
    typeof value === 'string' &&
    DATE_PATTERN.test(value) &&
    dayjs.utc(value, DATE_ONLY_FORMAT, true).isValid()
  );
}

export function calendarDate(value: unknown): string {
  if (!isValidDateOnly(value)) throw new RangeError('Expected a valid calendar date (YYYY-MM-DD)');
  return value;
}

export function dateOnlyToDate(value: string): Date {
  return dayjs.utc(calendarDate(value), DATE_ONLY_FORMAT, true).toDate();
}

/** Read a database DATE, including the ISO UTC-midnight form from JSON caches. */
export function dateOnlyFromDate(value: Date | string): string {
  if (typeof value === 'string' && isValidDateOnly(value)) return value;
  const date = parseInstant(value);
  if (date.toISOString().slice(11) !== '00:00:00.000Z') {
    throw new RangeError('Expected a UTC-midnight DATE adapter; use instantDateInZone for an instant');
  }
  return calendarDate(date.toISOString().slice(0, 10));
}

export function localTime(value: unknown): string {
  if (typeof value !== 'string' || !TIME_PATTERN.test(value)) {
    throw new RangeError('Expected local time HH:mm or HH:mm:ss, without an offset');
  }
  return value.endsWith(':00') && value.length === 8 ? value.slice(0, 5) : value;
}

export function timeOnlyToDate(value: string): Date {
  const time = localTime(value);
  return new Date(`1970-01-01T${time.length === 5 ? `${time}:00` : time}.000Z`);
}

export function timeOnlyFromDate(value: Date | string): string {
  if (typeof value === 'string' && TIME_PATTERN.test(value)) return localTime(value);
  const iso = parseInstant(value).toISOString();
  if (!iso.startsWith('1970-01-01T') || !iso.endsWith('.000Z')) {
    throw new RangeError('Expected a TIME(0) adapter anchored on 1970-01-01 UTC');
  }
  return localTime(iso.slice(11, 19));
}

export function localDateTime(value: unknown): string {
  if (typeof value !== 'string' || !/^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}$/.test(value)) {
    throw new RangeError('Expected local datetime YYYY-MM-DDTHH:mm:ss, without an offset');
  }
  calendarDate(value.slice(0, 10));
  localTime(value.slice(11));
  return value;
}

/** An instant must identify an offset. Never interpret naive text in the host TZ. */
export function parseInstant(value: unknown): Date {
  if (value instanceof Date) {
    if (!Number.isFinite(value.getTime())) throw new RangeError('Invalid instant');
    return new Date(value.getTime());
  }
  const match = typeof value === 'string' ? INSTANT_PATTERN.exec(value) : null;
  if (!match || !isValidDateOnly(match[1]))
    throw new RangeError('Expected an ISO datetime with Z or an explicit offset');
  const date = new Date(value as string);
  if (!Number.isFinite(date.getTime())) throw new RangeError('Invalid instant');
  return date;
}

export function instantIso(value: unknown): string {
  return parseInstant(value).toISOString();
}

function assertTimeZone(timeZone: string): string {
  if (!timeZone) throw new RangeError('A timezone is required');
  new Intl.DateTimeFormat('en', { timeZone }).format(0);
  return timeZone;
}

export function isTimeZone(timeZone: string): boolean {
  try {
    assertTimeZone(timeZone);
    return true;
  } catch {
    return false;
  }
}

/** A stored zone the runtime does not know falls back to `fallback` (UTC) rather than failing the caller. */
export function safeZone(timeZone: string | null | undefined, fallback = 'UTC'): string {
  return timeZone && isTimeZone(timeZone) ? timeZone : fallback;
}

/** An instant `days` × 24 h later (negative for earlier). For calendar dates use `addCalendarDays`. */
export function addDays(value: Date, days: number): Date {
  return new Date(parseInstant(value).getTime() + days * DAY_MS);
}

export function instantDateInZone(value: Date | string, timeZone: string): string {
  return dayjs(parseInstant(value)).tz(assertTimeZone(timeZone)).format(DATE_ONLY_FORMAT);
}

export function todayInTimeZone(timeZone: string, now: Date = new Date()): string {
  return instantDateInZone(now, timeZone);
}

export function addCalendarDays(value: string, days: number): string {
  if (!Number.isInteger(days)) throw new RangeError('Calendar days must be an integer');
  return calendarDate(dayjs.utc(calendarDate(value)).add(days, 'day').format(DATE_ONLY_FORMAT));
}

export function addCalendarMonths(value: string, months: number): string {
  if (!Number.isInteger(months)) throw new RangeError('Calendar months must be an integer');
  return calendarDate(dayjs.utc(calendarDate(value)).add(months, 'month').format(DATE_ONLY_FORMAT));
}

export function calendarDaysBetween(from: string, to: string): number {
  return (dateOnlyToDate(to).getTime() - dateOnlyToDate(from).getTime()) / DAY_MS;
}

export function calendarDateRange(from: string, to: string): string[] {
  const count = calendarDaysBetween(from, to);
  return count < 0 ? [] : Array.from({ length: count + 1 }, (_, i) => addCalendarDays(from, i));
}
