/** Formatting shared by every template. */

/**
 * Absolute dates only — no "in 3 days". Mail is read at an unknown delay from
 * when it was sent, so a relative date can be wrong by the time it is seen.
 */
export function date(value: Date | string, timeZone = 'UTC'): string {
  const d = typeof value === 'string' ? new Date(value) : value;
  return new Intl.DateTimeFormat('en-US', {
    // DATE strings keep their day; event timestamps use the explicit display zone.
    timeZone: typeof value === 'string' && /^\d{4}-\d{2}-\d{2}$/.test(value) ? 'UTC' : timeZone,
    month: 'long',
    day: 'numeric',
    year: 'numeric',
  }).format(d);
}

/**
 * Date plus time, e.g. `October 25, 2026, 3:00 PM MST` — for the one class of
 * line that needs a deadline, not just a day: a hold or payment window. Always
 * carries the zone name, because "3:00 PM" alone is ambiguous once the mail
 * outlives the reader's own timezone assumption.
 */
export function dateTime(value: Date | string, timeZone: string): string {
  const d = typeof value === 'string' ? new Date(value) : value;
  return new Intl.DateTimeFormat('en-US', {
    timeZone,
    month: 'long',
    day: 'numeric',
    year: 'numeric',
    hour: 'numeric',
    minute: '2-digit',
    timeZoneName: 'short',
  }).format(d);
}
