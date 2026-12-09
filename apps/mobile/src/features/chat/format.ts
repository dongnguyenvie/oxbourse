import { DAY_MS } from '@repo/core';
import type { TFunction } from 'i18next';
import { formatDate, formatTime } from '@/shared/utils/format-date';

function startOfDay(date: Date): number {
  return new Date(date.getFullYear(), date.getMonth(), date.getDate()).getTime();
}

/** Local calendar day, for day separators. */
function dayKey(iso: string): number {
  return startOfDay(new Date(iso));
}

function timeLabel(iso: string): string {
  return formatTime(iso);
}

/** List row time (CHA-22): today a time, this week a weekday, older a date. */
export function rowTimeLabel(iso: string): string {
  const date = new Date(iso);
  const days = Math.round((startOfDay(new Date()) - startOfDay(date)) / DAY_MS);
  if (days <= 0) return timeLabel(iso);
  if (days < 7) return formatDate(date, 'weekday');
  return formatDate(date, 'dayMonth');
}

/** Day separator in the chat: Today, Yesterday, else the full date. */
export function dayLabel(iso: string, t: TFunction): string {
  const days = Math.round((startOfDay(new Date()) - dayKey(iso)) / DAY_MS);
  if (days <= 0) return t('chat.today');
  if (days === 1) return t('chat.yesterday');
  return formatDate(iso, 'full');
}

/** CHA-20: exact up to 99, then "99+". */
export function unreadLabel(count: number): string {
  return count > 99 ? '99+' : String(count);
}
